"""İçme suyu şebekesi hakemi: rastgele halkalı ağları EPANET 2.2 ile çözer (wntr paketiyle: pip install wntr).

Kullanım: python3 epanet_ornek.py > ../crates/pegax-pipe/tests/epanet.txt
Satırlar: `ağ yasa`, `dugum debi(m³/s) depo(ya da -) yük`, `boru a b boy çap pürüzlülük yersel debi`, `pompa a b q h debi`.
"""
import random
import tempfile

import wntr


def network(name, law, side, pump):
    rnd = random.Random(name)
    wn = wntr.network.WaterNetworkModel()
    o = wn.options.hydraulic
    o.headloss = law
    o.accuracy = 1e-8
    o.trials = 400
    o.viscosity = 1.004e-6 / 1.0219e-6  # wntr EPANET'e göreli değer yazar (1 cSt = 1,0219e-6 m²/s)
    ids = [f"N{i}" for i in range(side * side)]
    wn.add_reservoir(ids[0], base_head=80.0)
    if not pump:
        wn.add_reservoir(ids[-1], base_head=74.0)
    for i in ids[1:] if pump else ids[1:-1]:
        wn.add_junction(i, base_demand=rnd.choice([0, 1, 2, 3, 5]) / 1000, elevation=0.0)
    links = []
    for i in range(side * side):
        for j in ([i + 1] if i % side + 1 < side else []) + ([i + side] if i + side < side * side else []):
            if pump and i == 0:
                if j == 1:
                    wn.add_curve("C", "HEAD", [(0.06, 40.0)])
                    wn.add_pump("P", ids[0], ids[1], "HEAD", "C")
                    links.append(("P", 0, 1, None))
                continue
            p = (round(rnd.uniform(50, 400), 1), rnd.choice([0.1, 0.125, 0.15, 0.2, 0.3]), rnd.choice([100, 130, 140]) if law == "H-W" else rnd.choice([0.1, 0.25, 1.5]), rnd.choice([0, 0, 2.5]))
            n = f"L{len(links)}"
            wn.add_pipe(n, ids[i], ids[j], length=p[0], diameter=p[1], roughness=p[2] if law == "H-W" else p[2] / 1000, minor_loss=p[3])
            links.append((n, i, j, p))
    with tempfile.TemporaryDirectory() as d:
        r = wntr.sim.EpanetSimulator(wn).run_sim(file_prefix=f"{d}/x")
    print("ag", law)
    for i in ids:
        n = wn.get_node(i)
        fixed = isinstance(n, wntr.network.Reservoir)
        print("dugum", 0 if fixed else n.base_demand, n.base_head if fixed else "-", r.node["head"][i].iloc[0])
    for n, a, b, p in links:
        q = r.link["flowrate"][n].iloc[0]
        print("pompa", a, b, 0.06, 40.0, q) if p is None else print("boru", a, b, p[0], p[1], p[2] if law == "H-W" else p[2] / 1000, p[3], q)


for law in "H-W", "D-W":
    network(f"{law} iki depo", law, 7, False)
    network(f"{law} pompa", law, 6, True)
