import { BASE } from "@/shared/site";

export default function NotFound() {
  return (
    <main style={{ display: "grid", placeContent: "center", gap: 24, minHeight: "100svh", padding: 24 }}>
      <h1 style={{ fontSize: 48 }}>This tile is missing</h1>
      <a href={`${BASE}/`}>Back to Tessera</a>
    </main>
  );
}
