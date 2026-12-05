// One in-flight initializer, including registration, with retry after failure.
export async function initializeOnce(entry, initialize) {
  if (entry.engine) return entry.engine;
  if (entry.loading) return entry.loading;
  entry.loading = Promise.resolve().then(initialize).then(engine => {
    entry.engine = engine;
    return engine;
  });
  try { return await entry.loading; }
  finally { entry.loading = null; }
}
