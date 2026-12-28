> **WARNING: NOT TESTED ON REAL HARDWARE.** This software, with its sounds and its studio, has been
> tested in a simulator only. Our records name no firmware or sound of this project that was loaded onto
> a real unit, and nothing here counts as tested on one. For one command to a real unit they do not say
> which program sent it. Loading it can make your unit unusable for good, and may damage it or what is
> connected to it; very loud sound can harm speakers and hearing. There may be no way back to the
> original firmware. Do not load it onto a unit you cannot afford to lose. You use it at your own risk.
>
> This is an independent, unofficial project for the Line 6 Helix LT. It is not affiliated with,
> endorsed by or approved by Line 6 or Yamaha Guitar Group. Line 6 and Helix are trademarks of their
> owners and are used here only to say which unit this is for. Everything here is delivered as is,
> without any warranty; see the LICENSE file. None of this firmware has ever run on a real unit. It may
> damage a unit, and sound can suddenly be very loud.

# open-helixlt-sounds

The sound layer for open Helix LT firmware: a library of our own sounds as modules, Sound Studio in the browser or
as an app, the compiler that makes a module from Faust or C (`soundc`), and a converter for the player's own amplifier
models and impulse responses, with their licence. The unit plays amplifier models (`.nam`, WaveNet) of three shapes only:
nano, feather and a smaller one of ours (4x7-2x3). It refuses larger WaveNets, and LSTM and GRU models. Captures and
impulse responses of others are not in the library; users load their own.
See `docs/architecture.md`. Licence: GPL-3.0-or-later for every file of our own, and so is firmware that includes
these sounds; that is intended. Third-party code and fonts keep their licences (`docs/third-party.md`).

The tests on GitHub are new and have not had a complete green run yet.
An earlier history of this repository exists and is kept private.

`studio/start.sh` starts Sound Studio from a clean checkout and serves it at http://127.0.0.1:4173;
`studio/start.sh native` starts the native app. The script names what it needs.

The native app is one program with the page inside it. For all three systems there is the source and how to build it;
ready-made programs come when somebody has tried them. On Linux `studio/start.sh native` builds and starts the app. On
Windows and macOS `npm run native:build` in `studio/` makes it and its installer. Needed on each system:

| System | Needed beside Rust and Node |
|---|---|
| Linux | `libwebkit2gtk-4.1-dev`, `librsvg2-dev` |
| Windows | the C++ build tools of Visual Studio (linker and `rc.exe`); WebView2, which Windows 11 has |
| macOS | the command line tools of Xcode |

The page needs an address of its own when it is served to others, such as `https://studio.example/` and not a folder
beside other pages: a browser gives all pages of one origin (scheme, name and port) the same store, and in it are the
player's sounds and the signing key. Serve it over HTTPS, which WebUSB, MIDI and live input ask for, and let the server
send `Content-Security-Policy: frame-ancestors 'none'`; the rest of that policy is in the page, where this part has no
effect. Nothing else runs on the server.

The files of the page (`studio/dist`) are the same on all systems and can be made on one of them. Who
builds them to compare them with ours needs the same commits in folders of the same names: in another folder
`convert.wasm` and `builder.wasm` came out with other bytes in our trial. The likely cause is that cargo names each
crate after its folder. The two builders of that trial made the same unit files of the 4 sounds that were built. The app
builds sounds with the builder of the page too, which can read no file of the computer. The program `soundc` on the
command line reads every file and asks every address that a source names: do not build a sound from somebody else with it.
The page needs no server of its own, only one that gives its files. It asks no address but its own and this computer:
the rule for that stands in `index.html`, and because it does not reach the workers in every browser, they close their
ways to the network themselves. If the
server can send headers, let it send the same rule as `Content-Security-Policy` with every file, as one more lock.
`node tools/native-check.mjs APP` in `studio/` starts the app on Linux, adds a new sound to the trial
unit, plays it into a sound server of its own that nobody hears, and tries whether anything in it reaches an address. The app has never been built or started on
Windows or macOS, and no installer has been tried on any system. The installers are not signed ([docs/ci.md](docs/ci.md#signing)).
