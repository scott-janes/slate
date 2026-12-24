// Images in Pages: a pasted or dropped file read as base64 for the core's
// `save_image`, and the preview's local images, which it shows as `data:`
// URLs read through the core (`page_image`): the strict CSP allows `data:`
// images, and the core only reads image files inside the Space.

/** The file's bytes as base64 (no `data:` prefix). */
export function base64Of(file: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).replace(/^data:[^,]*,/, ""));
    reader.onerror = () => reject(reader.error ?? new Error("the image couldn't be read"));
    reader.readAsDataURL(file);
  });
}

/** Whether an image link is a Page-relative file (no scheme, not absolute) the core can read. */
export function isLocalImage(link: string): boolean {
  return link !== "" && !link.startsWith("/") && !link.startsWith("#") && !/^[a-z][a-z0-9+.-]*:/i.test(link);
}
