# Changelog

Before version 1.0.0, any release can break what you built on the one before. Pin the exact version that you use.

## 0.1.0-alpha.1, not released yet

The first release. On PyPI it is called `0.1.0a1`. It holds what Python needs. The web version is built from the repository.

- **An engine** that mixes up to 64 sounds, with a level and a place for each, and one echo to share. The same seed and commands give the same samples on Linux, Mac and Windows, in Python, Rust and WebAssembly.
- **Fifty-one sounds:** twenty-nine that play by themselves, such as rain, surf and birds, and twenty-two instruments. [The list](docs/BUILT_IN.md) has every setting. Ten sounds of nature are being made again, so expect those to change: the tin roof, waterfall, drips, geyser, mud pots, leaves, wolves, geese, ravens and bees. Nine of the instruments still have to pass by ear.
- **[Sound files](docs/SOUNDS.md),** to make sounds of your own. The built-in ones are the same kind of file.
- **[Scene files](docs/FORMAT.md),** which hold the settings of a mix.
- **[Song files](docs/SONGS.md),** which hold notes in beats, and sheet music in MusicXML, to read and to write.
- **[Fitting to recordings](docs/RECORDINGS.md),** which changes the numbers of a sound until it behaves like a recording.
- **[A console](https://timbrel.awrylabs.com/)** in the browser, with a dial for every setting and the Python to match.
- **A smaller engine** for a web page or a Rust program that needs only some of this.
