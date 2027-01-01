/** Where the site lies on its domain: empty at the root, the same as `base_path` of volt.toml. */
export const BASE = "";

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
