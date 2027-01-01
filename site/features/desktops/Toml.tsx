import styles from "./desktops.module.css";

/** Strings, names before `=`, tables; the rest stays plain. */
const TOKENS = /("[^"]*")|(\[\[.*?\]\])|([\w-]+)(?=\s*=)/g;

/** Glyphs of the icon font of Windows, which no other font can show. */
const escaped = (glyph: string) => `\\u${glyph.charCodeAt(0).toString(16)}`;

/** A layout file, with its long lists broken so that they fit a column. */
export function Toml({ source }: { source: string }) {
  const text = source.replace(/[\ue000-\uf8ff]/g, escaped).replace(/, (?=["{][^}\]]*)(?![^{]*\})/g, ",\n  ").replace(/= \[(?=.*\n {2})/g, "= [\n  ");
  const parts: React.ReactNode[] = [];
  let end = 0;
  for (const match of text.matchAll(TOKENS)) {
    const kind = match[1] ? "string" : match[2] ? "table" : "name";
    parts.push(text.slice(end, match.index), <i key={match.index} data-kind={kind}>{match[0]}</i>);
    end = match.index + match[0].length;
  }
  parts.push(text.slice(end));
  return (
    <pre className={styles.code} tabIndex={0}>
      <code>{parts}</code>
    </pre>
  );
}
