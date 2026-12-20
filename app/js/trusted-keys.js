// Publisher keys the app trusts. Packages signed by these show as "Verified".
// Packages with a valid signature from any other key still open, but are flagged "Unverified publisher".
// Change with: bsr trust add|remove (see docs/SIGNING.md, "Changing keys").
export const TRUSTED_KEYS = [
  { name: "Bible Speed Reader", publicKey: '5qKccUHyrvQCmDfC3zAg1UjfTMLudWmr/t1iGChrStA=' },
];
