import type { ErrorBody, ErrorCode } from "../../src/lib/generated/api.ts";
import type { PlannedErrorCode } from "../../src/lib/data/problems.ts";

/** The JSON-RPC number of the errors that JSON-RPC names itself. All the others have one number. */
const numbers: Partial<Record<ErrorCode | PlannedErrorCode, number>> = { bad_request: -32600, unknown_method: -32601, bad_params: -32602, internal: -32603 };

/** A problem with a name, which the interface puts in words. */
export class ApiError extends Error {
  readonly code: ErrorCode | PlannedErrorCode;

  constructor(code: ErrorCode | PlannedErrorCode, message: string = code) {
    super(message);
    this.code = code;
  }
}

export function errorBody(error: unknown): ErrorBody {
  const code = error instanceof ApiError ? error.code : "internal";
  return { code: numbers[code] ?? -32000, message: error instanceof Error ? error.message : String(error), data: { code: code as ErrorCode } };
}
