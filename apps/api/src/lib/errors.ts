import type { Request, Response } from "express";

export type ErrorBody = {
  code: string;
  message: string;
  details: unknown;
  requestId: string;
};

export function sendError(
  res: Response,
  req: Request,
  status: number,
  code: string,
  message: string,
  details: unknown = null,
): void {
  const body: ErrorBody = {
    code,
    message,
    details,
    requestId: req.requestId,
  };
  res.status(status).json(body);
}

export function sendInternalError(res: Response, req: Request): void {
  sendError(
    res,
    req,
    500,
    "INTERNAL",
    "Une erreur interne s’est produite.",
  );
}
