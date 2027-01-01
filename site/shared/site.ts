/** `base_path` of volt.toml: plain `<img>` and `<a>` need it written out. */
export const BASE = "/tessera";

export const asset = (path: string) => `${BASE}${path}`;

export const REPOSITORY = "https://github.com/redstone-md/tessera";
const LATEST = `${REPOSITORY}/releases/latest/download`;

export const LINKS = {
  repository: REPOSITORY,
  installer: `${LATEST}/tessera-setup.exe`,
  archive: `${LATEST}/tessera-win64.zip`,
  releases: `${REPOSITORY}/releases`,
  issues: `${REPOSITORY}/issues`,
  license: `${REPOSITORY}/blob/main/LICENSE`,
  contributing: `${REPOSITORY}/blob/main/CONTRIBUTING.md`,
  docs: (file: string) => `${REPOSITORY}/blob/main/docs/${file}.md`,
};
