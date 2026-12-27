// Keeps the whole mixer on the device, so that it opens without a network.

// scripts/build-web.sh fills in both. Any change to a file changes the name, so a page always
// gets all its files from one version. A new one takes over once every mixer tab is closed.
// Each file comes with its checksum. If the network still has an older one, nothing is kept, and
// the browser tries again on a later visit.
const VERSION = "unbuilt";
const FILES = [];

const PREFIX = "timbrel-mixer-";
const CACHE = PREFIX + VERSION;

self.addEventListener("install", (event) => {
  event.waitUntil(
    caches.open(CACHE).then((cache) =>
      // Past the browser's own cache, which may still hold an older version.
      cache.addAll(FILES.map(([file, integrity]) => new Request(file, { cache: "reload", integrity }))),
    ),
  );
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((names) =>
        Promise.all(
          names
            .filter((name) => name.startsWith(PREFIX) && name !== CACHE)
            .map((name) => caches.delete(name)),
        ),
      )
      // The first visit too, so that its first Play works offline and gets this version's engine.
      .then(() => self.clients.claim()),
  );
});

self.addEventListener("fetch", (event) => {
  // The page has two addresses, and is kept under the short one.
  const address = event.request.url.replace(/\/index\.html(?=$|[?#])/, "/");
  event.respondWith(
    caches
      .open(CACHE)
      .then((cache) => cache.match(address, { ignoreSearch: true }))
      // A browser can lose or lock what it kept. Then the page still works online.
      .catch(() => undefined)
      .then((kept) => kept ?? fetch(event.request)),
  );
});
