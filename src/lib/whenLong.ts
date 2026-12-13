/** Waits for `work`. `show(true)` is called only once it takes long, and `show(false)` when it ends after that. */
export async function whenLong<T>(work: Promise<T>, show: (on: boolean) => void): Promise<T> {
  let shown = false;
  const timer = setTimeout(() => show((shown = true)), 500);
  try {
    return await work;
  } finally {
    clearTimeout(timer);
    if (shown) show(false);
  }
}
