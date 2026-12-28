# repo-policy

Tests that check this repository against its own rules (`CONTRIBUTING.md`), run by `cargo test`
in CI. Functional unit `FU-SND-POLICY` in the engineering model.

| test | rule |
|---|---|
| `licence_fields` | the workspace licence is GPL-3.0-or-later and every crate inherits it |
| `files_state_one_licence` | every file that states a licence states GPL-3.0-or-later; an exception is listed in the test and named in the README |
| `node_packages_state_the_licence` | every `package.json` states GPL-3.0-or-later |
| `licence_list_is_gpl3_compatible` | the allow list of `deny.toml` holds the repository's licence and none that GPLv3 cannot include, and has no exceptions |
| `dependencies_recorded` | every registry crate in `Cargo.lock` is listed in `docs/third-party.md` here or, when a sibling repository's path dependency brings it in, in that sibling's |
| `no_vendor_names` | no tracked text file contains a vendor or vendor-product name (checked by hash, so the names do not appear here either), except the notice on affiliation and trademarks, word for word |
| `no_firmware_or_content_files` | no tracked firmware images, vendor tool output, captures, impulse responses or build directories |
| `hardware_loop_check_not_disabled` | no build script, CI workflow or tool call switches off the hardware-loop restriction check, except a line naming a reviewed PGR exception |
| `behaviour_files_cite_sources` | every source file of the modelling crates cites its source document (exempt list in the test, each with its reason) |
| `no_private_matter_in_a_file` (`private.rs`) | no tracked text file quotes the owner, holds a mail address or a path of somebody's computer; a reader has to look for the rest |
| `records_name_files_that_are_there` (`names.rs`) | the model, the documentation and the lists of the library name no file that is missing: each stands here or in `names-elsewhere.txt` with its place or a reason, and neighbours are compared |

A failure names the file and the rule. Fix the file; change the rule only with a
decision in `model/decisions.yml`.
