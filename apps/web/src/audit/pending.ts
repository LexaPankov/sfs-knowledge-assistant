// Hands a file dropped on the home page to the audit page, which starts right away.
let pending: File | undefined;
export const setPendingFile = (f: File) => { pending = f; };
export const takePendingFile = () => { const f = pending; pending = undefined; return f; };
