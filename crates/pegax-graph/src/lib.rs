//! Bağımlılık grafı: bir girdi değişince yalnız etkilenen zincir, bağımlılık sırasıyla yeniden hesaplanır.
//!
//! - Yeni değer eskisine eşitse zincir orada kesilir (değişmeyen sonuç aşağı yayılmaz).
//! - Düğüm yalnız var olan düğümlere bağlanabilir; [`Graph::rewire`] döngüyü reddeder. Graf hep döngüsüzdür.
//! - Hesap tembeldir: [`Graph::set`] yalnız işaretler, [`Graph::update`] hesaplar. Art arda değişiklikler tek geçişte işlenir.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphError {
    /// Hesaplanan düğüme dışarıdan değer atanamaz.
    NotAnInput,
    /// Girdi düğümünün bağımlılığı olmaz.
    NotComputed,
    /// Bağlantı döngü oluştururdu.
    Cycle,
}

impl std::fmt::Display for GraphError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            GraphError::NotAnInput => "düğüm girdi değil",
            GraphError::NotComputed => "düğüm hesaplanan türde değil",
            GraphError::Cycle => "bağımlılık döngüsü",
        })
    }
}
impl std::error::Error for GraphError {}

type Compute<V> = Box<dyn Fn(&[&V]) -> V + Send>;

struct Node<V> {
    value: V,
    compute: Option<Compute<V>>,
    deps: Vec<NodeId>,
    users: Vec<NodeId>,
    /// En uzun bağımlılık yolu; küçükten büyüğe işlenince her düğüm en çok bir kez hesaplanır.
    level: u32,
    dirty: bool,
}

pub struct Graph<V> {
    nodes: Vec<Node<V>>,
    dirty: Vec<NodeId>,
    changed_inputs: Vec<NodeId>,
}

impl<V: PartialEq> Default for Graph<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V: PartialEq> Graph<V> {
    pub fn new() -> Self {
        Graph { nodes: vec![], dirty: vec![], changed_inputs: vec![] }
    }

    pub fn input(&mut self, value: V) -> NodeId {
        self.push(Node { value, compute: None, deps: vec![], users: vec![], level: 0, dirty: false })
    }

    /// Hesaplanan düğüm; değeri hemen hesaplanır. `f`, bağımlılıkların değerlerini `deps` sırasıyla alır.
    pub fn computed(&mut self, deps: &[NodeId], f: impl Fn(&[&V]) -> V + Send + 'static) -> NodeId {
        self.update();
        let value = f(&deps.iter().map(|d| self.get(*d)).collect::<Vec<_>>());
        let level = self.level_for(deps);
        let id = self.push(Node { value, compute: Some(Box::new(f)), deps: deps.to_vec(), users: vec![], level, dirty: false });
        for d in deps {
            self.at_mut(*d).users.push(id);
        }
        id
    }

    /// Son hesaplanan değer (bekleyen değişiklik varsa önce [`update`](Self::update)).
    pub fn get(&self, id: NodeId) -> &V {
        &self.nodes[id.0 as usize].value
    }

    /// Girdi değerini değiştirir ve bağımlıları işaretler. Değer aynıysa hiçbir şey olmaz.
    pub fn set(&mut self, id: NodeId, value: V) -> Result<(), GraphError> {
        let n = self.at_mut(id);
        if n.compute.is_some() {
            return Err(GraphError::NotAnInput);
        }
        if n.value == value {
            return Ok(());
        }
        n.value = value;
        self.changed_inputs.push(id);
        self.mark_users(id);
        Ok(())
    }

    /// Hesaplanan düğümün bağımlılıklarını değiştirir (ör. yüzeyi başka hizaya bağlama).
    pub fn rewire(&mut self, id: NodeId, deps: &[NodeId]) -> Result<(), GraphError> {
        if self.at_mut(id).compute.is_none() {
            return Err(GraphError::NotComputed);
        }
        // id'den aşağı inilerek yeni bağımlılıklardan birine ulaşılıyorsa döngü olur
        let mut seen = vec![false; self.nodes.len()];
        let mut stack = vec![id];
        while let Some(n) = stack.pop() {
            if std::mem::replace(&mut seen[n.0 as usize], true) {
                continue;
            }
            stack.extend(&self.nodes[n.0 as usize].users);
        }
        if deps.iter().any(|d| seen[d.0 as usize]) {
            return Err(GraphError::Cycle);
        }
        for d in std::mem::take(&mut self.at_mut(id).deps) {
            self.at_mut(d).users.retain(|u| *u != id);
        }
        for d in deps {
            self.at_mut(*d).users.push(id);
        }
        self.at_mut(id).deps = deps.to_vec();
        self.relevel(id);
        self.mark(id);
        Ok(())
    }

    /// Etkilenen zinciri hesaplar; değeri gerçekten değişen düğümleri (girdiler dahil) döndürür — ekran yalnız bunları yeniler.
    pub fn update(&mut self) -> Vec<NodeId> {
        let mut changed = std::mem::take(&mut self.changed_inputs);
        changed.sort();
        changed.dedup();
        let mut heap: BinaryHeap<_> = self.dirty.drain(..).map(|d| Reverse((self.nodes[d.0 as usize].level, d))).collect();
        while let Some(Reverse((_, id))) = heap.pop() {
            let n = &self.nodes[id.0 as usize];
            let args: Vec<&V> = n.deps.iter().map(|d| self.get(*d)).collect();
            let v = n.compute.as_ref().expect("yalnız hesaplanan düğümler işaretlenir")(&args);
            let n = self.at_mut(id);
            n.dirty = false;
            if n.value == v {
                continue; // sonuç aynı: zincir burada kesilir
            }
            n.value = v;
            changed.push(id);
            self.mark_users(id);
            heap.extend(self.dirty.drain(..).map(|d| Reverse((self.nodes[d.0 as usize].level, d))));
        }
        changed
    }

    fn push(&mut self, n: Node<V>) -> NodeId {
        self.nodes.push(n);
        NodeId(self.nodes.len() as u32 - 1)
    }
    fn at_mut(&mut self, id: NodeId) -> &mut Node<V> {
        &mut self.nodes[id.0 as usize]
    }
    fn level_for(&self, deps: &[NodeId]) -> u32 {
        deps.iter().map(|d| self.nodes[d.0 as usize].level + 1).max().unwrap_or(0)
    }
    fn mark(&mut self, id: NodeId) {
        if !std::mem::replace(&mut self.at_mut(id).dirty, true) {
            self.dirty.push(id);
        }
    }
    fn mark_users(&mut self, id: NodeId) {
        for k in 0..self.nodes[id.0 as usize].users.len() {
            self.mark(self.nodes[id.0 as usize].users[k]);
        }
    }
    fn relevel(&mut self, id: NodeId) {
        let mut stack = vec![id];
        while let Some(n) = stack.pop() {
            let l = self.level_for(&self.nodes[n.0 as usize].deps);
            if l != self.nodes[n.0 as usize].level {
                self.at_mut(n).level = l;
                stack.extend(&self.nodes[n.0 as usize].users);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    use std::sync::Arc;

    fn counted(c: &Arc<AtomicU32>, f: fn(&[&i64]) -> i64) -> impl Fn(&[&i64]) -> i64 + Send + 'static {
        let c = c.clone();
        move |a| {
            c.fetch_add(1, Relaxed);
            f(a)
        }
    }

    #[test]
    fn only_affected_chain_is_recomputed() {
        let (ca, cb) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
        let mut g = Graph::new();
        let (a, b) = (g.input(1), g.input(10));
        let a2 = g.computed(&[a], counted(&ca, |v| v[0] * 2));
        let b2 = g.computed(&[b], counted(&cb, |v| v[0] * 2));
        let sum = g.computed(&[a2, b2], |v| v[0] + v[1]);
        g.set(a, 5).unwrap();
        assert_eq!(g.update(), vec![a, a2, sum]);
        assert_eq!(*g.get(sum), 30);
        assert_eq!((ca.load(Relaxed), cb.load(Relaxed)), (2, 1));
        assert!(g.update().is_empty());
    }

    /// Elmas: ortak alt düğüm iki koldan işaretlense de tek kez ve kollar bittikten sonra hesaplanır.
    #[test]
    fn diamond_computes_once() {
        let c = Arc::new(AtomicU32::new(0));
        let mut g = Graph::new();
        let a = g.input(1);
        let l = g.computed(&[a], |v| v[0] + 1);
        let r0 = g.computed(&[a], |v| v[0] * 10);
        let r = g.computed(&[r0], |v| v[0] + 1);
        let s = g.computed(&[l, r], counted(&c, |v| v[0] + v[1]));
        g.set(a, 2).unwrap();
        g.update();
        assert_eq!((*g.get(s), c.load(Relaxed)), (24, 2));
    }

    #[test]
    fn equal_result_cuts_the_chain() {
        let c = Arc::new(AtomicU32::new(0));
        let mut g = Graph::new();
        let a = g.input(3i64);
        let sign = g.computed(&[a], |v| v[0].signum());
        let _down = g.computed(&[sign], counted(&c, |v| v[0] * 100));
        g.set(a, 7).unwrap();
        assert_eq!(g.update(), vec![a]);
        assert_eq!(c.load(Relaxed), 1);
    }

    #[test]
    fn rewire_rejects_cycles_and_recomputes() {
        let mut g = Graph::new();
        let (a, b) = (g.input(1), g.input(100));
        let x = g.computed(&[a], |v| v[0] + 1);
        let y = g.computed(&[x], |v| v[0] + 1);
        assert_eq!(g.rewire(x, &[y]), Err(GraphError::Cycle));
        assert_eq!(g.rewire(x, &[x]), Err(GraphError::Cycle));
        assert_eq!(g.rewire(a, &[b]), Err(GraphError::NotComputed));
        assert_eq!(g.set(x, 1), Err(GraphError::NotAnInput));
        g.rewire(x, &[b]).unwrap();
        g.update();
        assert_eq!(*g.get(y), 102);
        g.set(a, 50).unwrap();
        assert_eq!(g.update(), vec![a]);
    }
}
