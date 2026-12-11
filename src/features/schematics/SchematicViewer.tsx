/** 3D önizleme (Task 9'da three.js ile doldurulur). */
export function SchematicViewer({ path }: { instanceId: string; path: string }) {
  return <div data-path={path} className="flex-1 rounded-lg border border-line bg-surface-1" />;
}
