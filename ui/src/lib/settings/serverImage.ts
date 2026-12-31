import { readMimeType } from "$lib/chats/attachments";

/** As wide and high as an image is kept, which is sharp at every size it is shown at. */
const side = 128;

/** A picked file that can't be an image of a server. The message is for the user. */
export class BadImageError extends Error {}

/** Makes a square PNG of the middle of an image. An animation keeps its first picture. */
export async function squareImage(file: File): Promise<Uint8Array<ArrayBuffer>> {
  const start = new Uint8Array(await file.slice(0, 12).arrayBuffer());
  if (!readMimeType(start)?.startsWith("image/")) throw new BadImageError("Not a PNG, JPEG, WebP or GIF image");
  const image = await createImageBitmap(file).catch(() => {
    throw new BadImageError("The image can't be read");
  });
  const canvas = new OffscreenCanvas(side, side);
  const context = canvas.getContext("2d");
  if (!context) throw new BadImageError("The image can't be read");
  const cut = Math.min(image.width, image.height);
  context.imageSmoothingQuality = "high";
  context.drawImage(image, (image.width - cut) / 2, (image.height - cut) / 2, cut, cut, 0, 0, side, side);
  image.close();
  const square = await canvas.convertToBlob({ type: "image/png" });
  return new Uint8Array(await square.arrayBuffer());
}
