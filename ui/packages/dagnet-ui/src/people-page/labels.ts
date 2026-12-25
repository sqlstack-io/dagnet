// Words the People pages share: how an account signs in, and an error as a person reads it.
import type { AccountSource } from "../people";

export const accountSourceLabel: Record<AccountSource, string> = {
  oidc: "Single sign-on",
  trusted_proxy: "Trusted proxy",
  password: "Password",
};

export function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
