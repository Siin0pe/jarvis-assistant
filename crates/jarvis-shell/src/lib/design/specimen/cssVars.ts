/** The computed value of each custom property `names` lists, on `element`. */
export function readCssVars(element: Element, names: readonly string[]): Record<string, string> {
  const style = getComputedStyle(element);
  return Object.fromEntries(names.map((name) => [name, style.getPropertyValue(name).trim()]));
}
