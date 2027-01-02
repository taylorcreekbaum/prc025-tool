// Reading a drawing back, for the tests of the plots: the elements of
// rendered markup with their attributes, and the vertices of path data.
// The tests run without a browser, so a drawing is rendered to markup and
// read here; a test then puts every vertex back through the scales of the
// plot and compares it with the plot data.

export interface MarkupElement {
  readonly tag: string;
  readonly attributes: Readonly<Record<string, string>>;
  /** Text between the start tag and the next tag; empty for an element that holds elements. */
  readonly text: string;
  /** Place of the start tag in the markup. */
  readonly at: number;
}

const ENTITIES: Readonly<Record<string, string>> = { "&amp;": "&", "&lt;": "<", "&gt;": ">", "&quot;": '"', "&#x27;": "'", "&#39;": "'" };

export function decodeEntities(text: string): string {
  return text.replace(/&(?:amp|lt|gt|quot|#x27|#39);/g, (entity) => ENTITIES[entity] ?? entity);
}

/** Every element of the markup, in the order of their start tags. */
export function elementsOf(markup: string): MarkupElement[] {
  const found: MarkupElement[] = [];
  const tagPattern = /<([a-zA-Z][\w-]*)((?:\s+[\w:-]+(?:="[^"]*")?)*)\s*\/?>([^<]*)/g;
  for (const match of markup.matchAll(tagPattern)) {
    const attributes: Record<string, string> = {};
    for (const attribute of (match[2] ?? "").matchAll(/([\w:-]+)(?:="([^"]*)")?/g)) {
      const name = attribute[1];
      if (name !== undefined) attributes[name] = decodeEntities(attribute[2] ?? "");
    }
    found.push({ tag: match[1] ?? "", attributes, text: decodeEntities(match[3] ?? ""), at: match.index });
  }
  return found;
}

/** The elements with this tag name. */
export function elementsNamed(markup: string, tag: string): MarkupElement[] {
  return elementsOf(markup).filter((element) => element.tag === tag);
}

/** The class names of an element. */
export function classesOf(element: MarkupElement): string[] {
  return (element.attributes.class ?? "").split(/\s+/).filter((name) => name !== "");
}

/** Every class name the markup uses. */
export function classNamesIn(markup: string): string[] {
  const names = new Set<string>();
  for (const element of elementsOf(markup)) for (const name of classesOf(element)) names.add(name);
  return [...names].sort();
}

/**
 * The inside of the first element whose start tag holds `marker` (its
 * class attribute, say), up to the end tag that closes it. Elements of the
 * same name nested inside are counted.
 */
export function innerMarkup(markup: string, tag: string, marker: string): string {
  const open = new RegExp(`<${tag}\\b[^>]*>`, "g");
  let start = -1;
  let from = 0;
  for (const match of markup.matchAll(open)) {
    if (match[0].includes(marker)) {
      start = match.index;
      from = match.index + match[0].length;
      break;
    }
  }
  if (start < 0) throw new Error(`no <${tag}> with ${marker}`);
  const step = new RegExp(`<${tag}\\b[^>]*?(/?)>|</${tag}>`, "g");
  step.lastIndex = from;
  let depth = 1;
  for (let match = step.exec(markup); match; match = step.exec(markup)) {
    if (match[0].startsWith("</")) depth -= 1;
    else if (match[1] !== "/") depth += 1;
    if (depth === 0) return markup.slice(from, match.index);
  }
  throw new Error(`<${tag}> with ${marker} is not closed`);
}

export interface Vertex {
  readonly x: number;
  readonly y: number;
}

export interface SubPath {
  readonly vertices: Vertex[];
  readonly closed: boolean;
}

/**
 * The sub-paths of path data that is made of absolute `M`, `L` and `Z`
 * only, which is all a line of plot data is written with. Anything else is
 * an error: a curve command would be a point the data do not hold.
 */
export function parsePath(d: string): SubPath[] {
  const paths: SubPath[] = [];
  let current: { vertices: Vertex[]; closed: boolean } | null = null;
  const token = /([A-Za-z])([^A-Za-z]*)/g;
  for (const match of d.matchAll(token)) {
    const command = match[1] ?? "";
    const numbers = (match[2] ?? "").trim() === "" ? [] : (match[2] ?? "").trim().split(/[\s,]+/).map(Number);
    if (command === "Z") {
      if (!current || numbers.length !== 0) throw new Error(`bad Z in ${d}`);
      current.closed = true;
      continue;
    }
    if (command !== "M" && command !== "L") throw new Error(`path command ${command} in ${d}`);
    const [x, y] = numbers;
    if (numbers.length !== 2 || x === undefined || y === undefined || !Number.isFinite(x) || !Number.isFinite(y)) {
      throw new Error(`bad coordinates in ${d}`);
    }
    if (command === "M") {
      current = { vertices: [], closed: false };
      paths.push(current);
    }
    if (!current) throw new Error(`L before M in ${d}`);
    current.vertices.push({ x, y });
  }
  return paths;
}

/** All vertices of path data, in order. */
export function verticesOf(d: string): Vertex[] {
  return parsePath(d).flatMap((path) => path.vertices);
}

/** The offset of a `translate(x y)` at the start of a transform. */
export function translationOf(transform: string | undefined): Vertex {
  const match = /^translate\(\s*(-?[\d.eE+-]+)[\s,]+(-?[\d.eE+-]+)\s*\)/.exec(transform ?? "");
  if (!match) throw new Error(`no translate in ${String(transform)}`);
  return { x: Number(match[1]), y: Number(match[2]) };
}

/** The angle of a `rotate(a)` in a transform, degrees; 0 when it has none. */
export function rotationOf(transform: string | undefined): number {
  const match = /rotate\(\s*(-?[\d.eE+-]+)\s*\)/.exec(transform ?? "");
  return match ? Number(match[1]) : 0;
}

/**
 * Whether the markup is well-formed as XML as far as its tags go: every
 * start tag has its end tag in the right order, attributes are quoted, and
 * no `<` or `&` stands alone. Returns the first fault, or `null`.
 */
export function xmlFault(markup: string): string | null {
  const body = markup.replace(/^<\?xml[^>]*\?>\s*/, "");
  const stack: string[] = [];
  const piece = /<(\/?)([a-zA-Z][\w-]*)((?:\s+[\w:-]+="[^"<]*")*)\s*(\/?)>|([^<]+)|(<)/g;
  for (const match of body.matchAll(piece)) {
    if (match[6] !== undefined) return `stray < at ${match.index}`;
    if (match[5] !== undefined) {
      if (/&(?!(?:amp|lt|gt|quot|apos|#\d+|#x[0-9a-fA-F]+);)/.test(match[5])) return `stray & at ${match.index}`;
      continue;
    }
    const name = match[2] ?? "";
    if (match[1] === "/") {
      const open = stack.pop();
      if (open !== name) return `</${name}> closes <${String(open)}>`;
    } else if (match[4] !== "/") {
      stack.push(name);
    }
    if (/&(?!(?:amp|lt|gt|quot|apos|#\d+|#x[0-9a-fA-F]+);)/.test(match[3] ?? "")) return `stray & in <${name}>`;
  }
  return stack.length === 0 ? null : `<${String(stack[stack.length - 1])}> is not closed`;
}
