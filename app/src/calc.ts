/** Sayı kutularına ve komut satırına yazılan işlem: `12.5*2+0.3`, `3/4`, `(2+1)*4`. */

const NUMBER = /^(\d+[.,]?\d*|[.,]\d+)/;

/** İşlemin sonucu; anlaşılmazsa ya da sıfıra bölünürse NaN. Ondalık ayracı nokta ya da virgüldür. */
export function evaluate(text: string): number {
  const s = text.trim();
  let i = 0;
  const skip = () => {
    while (s[i] === " ") i++;
  };
  const unit = (): number => {
    skip();
    const sign = s[i];
    if (sign === "+" || sign === "-") {
      i++;
      // "--5" yazım yanlışıdır
      if (/[+\-\s]/.test(s[i] ?? " ")) return NaN;
      return sign === "-" ? -unit() : unit();
    }
    if (sign === "(") {
      i++;
      const v = sum();
      if (s[i++] !== ")") return NaN;
      skip();
      return v;
    }
    const m = NUMBER.exec(s.slice(i));
    if (!m) return NaN;
    i += m[0].length;
    skip();
    return Number(m[0].replace(",", "."));
  };
  const product = (): number => {
    let v = unit();
    while (s[i] === "*" || s[i] === "/") v = s[i++] === "*" ? v * unit() : v / unit();
    return v;
  };
  const sum = (): number => {
    let v = product();
    while (s[i] === "+" || s[i] === "-") v = s[i++] === "+" ? v + product() : v - product();
    return v;
  };
  const v = s ? sum() : NaN;
  return i === s.length && Number.isFinite(v) ? v : NaN;
}
