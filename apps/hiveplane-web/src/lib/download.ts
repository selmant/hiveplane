export interface DownloadFileOptions {
  filename: string;
  mimeType: string;
  content: BlobPart | BlobPart[];
}

export function downloadTextFile({
  filename,
  mimeType,
  content,
}: DownloadFileOptions): void {
  const parts = Array.isArray(content) ? content : [content];
  const blob = new Blob(parts, { type: mimeType });
  const objectUrl = URL.createObjectURL(blob);
  const anchor = document.createElement("a");

  anchor.href = objectUrl;
  anchor.download = filename;
  anchor.rel = "noopener";
  anchor.style.display = "none";

  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  URL.revokeObjectURL(objectUrl);
}

export function downloadYamlFile(filename: string, content: string): void {
  downloadTextFile({
    filename,
    mimeType: "text/yaml;charset=utf-8",
    content,
  });
}
