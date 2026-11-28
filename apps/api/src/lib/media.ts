const MAX_IMAGE_BYTES = 5 * 1024 * 1024;
const MAX_VIDEO_BYTES = 50 * 1024 * 1024;

export type DetectedMedia = {
  type: "IMAGE" | "VIDEO";
  mime: string;
  extension: string;
};

function tooBig(limit: number): Error {
  return Object.assign(new Error(`Fichier trop volumineux (maximum ${Math.round(limit / (1024 * 1024))} Mo).`), {
    status: 413,
    code: "PAYLOAD_TOO_LARGE",
  });
}

function badFormat(): Error {
  return Object.assign(
    new Error("Format refusé. Images : JPEG, PNG, WebP. Vidéos : MP4, WebM."),
    { status: 415, code: "UNSUPPORTED_MEDIA" },
  );
}

/** Le type est lu sur les octets, pas sur l’extension. */
export function detectMedia(buffer: Buffer): DetectedMedia {
  if (buffer.length >= 3 && buffer[0] === 0xff && buffer[1] === 0xd8 && buffer[2] === 0xff) {
    if (buffer.length > MAX_IMAGE_BYTES) throw tooBig(MAX_IMAGE_BYTES);
    return { type: "IMAGE", mime: "image/jpeg", extension: "jpg" };
  }
  if (
    buffer.length >= 8 &&
    buffer[0] === 0x89 &&
    buffer[1] === 0x50 &&
    buffer[2] === 0x4e &&
    buffer[3] === 0x47
  ) {
    if (buffer.length > MAX_IMAGE_BYTES) throw tooBig(MAX_IMAGE_BYTES);
    return { type: "IMAGE", mime: "image/png", extension: "png" };
  }
  if (
    buffer.length >= 12 &&
    buffer.toString("ascii", 0, 4) === "RIFF" &&
    buffer.toString("ascii", 8, 12) === "WEBP"
  ) {
    if (buffer.length > MAX_IMAGE_BYTES) throw tooBig(MAX_IMAGE_BYTES);
    return { type: "IMAGE", mime: "image/webp", extension: "webp" };
  }
  if (buffer.length >= 12 && buffer.toString("ascii", 4, 8) === "ftyp") {
    if (buffer.length > MAX_VIDEO_BYTES) throw tooBig(MAX_VIDEO_BYTES);
    return { type: "VIDEO", mime: "video/mp4", extension: "mp4" };
  }
  if (buffer.length >= 4 && buffer[0] === 0x1a && buffer[1] === 0x45 && buffer[2] === 0xdf && buffer[3] === 0xa3) {
    if (buffer.length > MAX_VIDEO_BYTES) throw tooBig(MAX_VIDEO_BYTES);
    return { type: "VIDEO", mime: "video/webm", extension: "webm" };
  }
  throw badFormat();
}
