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

Sound Studio (the web page and native app) now lives in the sibling repository
`open-sound-studio` (https://github.com/labeth/open-sound-studio), split out with its history.
The command-line module compiler `soundc` reads every file and asks every address that a source names:
do not build an untrusted sound with it; use Sound Studio's browser builder instead.
