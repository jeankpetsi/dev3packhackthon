declare module "multer" {
  import type { RequestHandler } from "express";

  interface Options {
    storage?: unknown;
    limits?: { fileSize?: number };
  }

  interface Instance {
    single(field: string): RequestHandler;
  }

  interface Multer {
    (options?: Options): Instance;
    memoryStorage(): unknown;
  }

  const multer: Multer;
  export default multer;
}
