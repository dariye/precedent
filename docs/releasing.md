# Releasing

A release starts from a form on GitHub's Actions page. Pushing a tag does nothing. The form builds precedent for Mac and Linux, makes the GitHub release, updates the Homebrew formula and, once it is set up, publishes to crates.io.

Nothing here has been run yet. Steps marked **maintainer** are done by hand, by the person who owns the repo. Steps marked **automatic** happen on their own.

## Settle these first

- **What history goes public.** Some commits on `main` carry a personal email address, and older versions of some files name other repos of the maintainer's. Both stay in the history. Going public also shows the pull requests, the pushed branches and the Actions logs. Either publish a cleaned copy from a new repo and keep this one private as the record, or publish this one as it is. Publishing can't be taken back.
- **The name on crates.io.** It isn't reserved. `curl -sS -A precedent-release -o /dev/null -w '%{http_code}\n' https://index.crates.io/pr/ec/precedent` prints 404 while it is free. If someone has taken it, stop and choose another name. The only way to hold a name is to publish the first version by hand sooner than step 11 does. That can't be undone and makes the code in the crate public, so whether to do it is the maintainer's choice.

The history question can change the repo's address. If it changes, update everything `git grep dariye/` finds, and run `dist generate`.

## Once, before the first release

| # | Step | Who | Undo |
|---|---|---|---|
| 1 | In GitHub's email settings, turn on "Keep my email addresses private", before the next merge. Then settle the history question above | maintainer | Can't be undone once the repo is public |
| 2 | Merge the release pull request (below) | maintainer | Revert it |
| 3 | On the Actions page, run the Release workflow from `main` and leave the tag as `dry-run`. Wait for four green builds | maintainer | Nothing to undo |
| 4 | Check that the crates.io name is still free (above), then make the repo public | maintainer | It can be made private again, but copies others made stay. Stars and watchers are lost |
| 5 | Create a public repo named `homebrew-tap`, with a README | maintainer | Delete it |
| 6 | Create a token for the tap and save it as the secret `HOMEBREW_TAP_TOKEN` | maintainer | Revoke the token and delete the secret |
| 7 | Sign in to crates.io and confirm an email address there | maintainer | Nothing to undo |

About step 3: the form only appears once `release.yml` is on `main`. `dry-run` builds all four targets on GitHub and publishes nothing. While the repo is private, Mac builds use up paid minutes faster than Linux ones.

About step 4: afterwards, check that the README's logo and badges load without signing in. Then upload `assets/link-preview.png` by hand, under the repo's Settings, General, Social preview. **Maintainer.** It can be changed or removed later. Also, anyone with write access, agents included, can start a real release from the form, from any branch. Before going public, limit that if your GitHub plan allows it: look under Settings, Actions, Policies for "workflow execution protections". GitHub's docs name no plan for it, and it can't stop an agent signed in as you.

About step 5: the tap needs its README, because the release checks the repo out and an empty repo has nothing to check out.

About step 6: the token must be for the tap only. dist passes every secret of this repo to the crates.io job, so that job can read this token too, and a wider token would give it more than it should ever have. Make a fine-grained token for `homebrew-tap` only, with Contents set to read and write. Give it an end date and note the date somewhere you will see it. Don't use a classic token with the `repo` scope, which can write to every repo you have.

### The release pull request

It makes the files say that precedent is released:

- Change the Status line in the README.
- Take out the sentence above the install commands: "Cargo, Homebrew, mise, the script and `npx skills add` work from the first release."
- In the README, move the "From source" steps into the block that opens under "Without Rust". Rename the block "Without Rust, or from source", and leave the C compiler line outside it.
- In `docs/setup.md` and `docs/commands.md`, take out each sentence that says something works "from the first release".
- Add the crates.io badge after the README's `precedent` badge: `[![crates.io](https://img.shields.io/crates/v/precedent)](https://crates.io/crates/precedent)`. It shows nothing useful until step 11.
- Take out `publish = false` in `Cargo.toml`, with the comment above it.
- Take out the test `crates_io_is_locked_until_the_first_release` in `tests/release.rs`, which guards that line.
- In `CHANGELOG.md`, replace "Not released yet." under 0.1.0 with the release date.
- Check that `grep -rn "released yet\|from the first release" src README.md CHANGELOG.md docs/setup.md docs/commands.md` finds nothing.

## The first release

| # | Step | Who | Undo |
|---|---|---|---|
| 8 | Run the name check again. If it doesn't print 404 and you didn't publish the name yourself, don't release. Check that `gh repo view <owner>/homebrew-tap` and `gh secret list` show the tap and the secret. Then run the Release workflow from `main` with the tag `v0.1.0` | maintainer | Delete the release and the tag. Downloads already made stay with whoever made them |
| 9 | Four builds, the GitHub release, the Homebrew formula | automatic | Revert the commit in the tap |
| 10 | On a clean machine, try the install script, Homebrew and mise, then `precedent init` and `precedent check`. Then try the workflow in `docs/setup.md` in a repo | maintainer | Nothing to undo |
| 11 | Publish the first version to crates.io by hand (below) | maintainer | **Can't be undone.** `cargo yank` only stops new projects picking it up |
| 12 | On crates.io, add this repo as a trusted publisher, then turn off publishing with tokens | maintainer | Turn it back on |

Run step 8 right after checking: a missing tap or secret is only found after the release is already out. If only the Homebrew job failed, fix the tap or the token, then choose "Re-run failed jobs". Don't start a new release.

Do steps 8 to 11 on the same day. Until step 11, someone else can take the name the README tells people to install.

crates.io comes last because it is the one step that can't be taken back. The release run skips it with a notice, since crates.io can only be told to trust this repo after the first version exists.

About step 11: the README on crates.io can never be changed for a version, and its logo and its links to `docs/` work only while the repo is public.

For step 11, make a token on crates.io that lasts one day and can only publish new crates. Then, from the released code:

```
git fetch --tags
git switch --detach v0.1.0
cargo login
cargo publish --locked
cargo logout
```

Revoke the token on crates.io.

For step 12, give crates.io the owner, the repo `precedent`, the workflow file `release.yml` and no environment. It has to be `release.yml`, not `publish-crates.yml`, because crates.io checks the workflow that started the run. From then on no long-lived secret is needed: each run gets a token that stops working when the job ends.

## The skills.sh badge

The repo has to be public first. Once `https://skills.sh/b/dariye/precedent` shows a real result, not "resource not found", add the badge in a small pull request of its own: `[![skills.sh](https://skills.sh/b/dariye/precedent)](https://skills.sh/dariye/precedent)`.

## Later releases

1. Open a pull request that raises `version` in `Cargo.toml` and in the two places `skill/SKILL.md` names it, and run `cargo build` so `Cargo.lock` follows. A test fails when they disagree. **Maintainer**, or an agent.
2. After it merges, run the Release workflow from `main` with the matching tag, such as `v0.2.0`. A tag that doesn't match the version is refused. **Maintainer.**
3. The builds, the GitHub release, the Homebrew formula and crates.io. **Automatic.**

`npx skills add` takes the skill from `main`, which can be newer than the released command. So raise the version in the same change as anything the skill needs from a newer command.

A version with a suffix, such as `0.2.0-rc.1`, is marked as a pre-release and goes to neither Homebrew nor crates.io.

If a release is bad, delete the GitHub release and its tag, revert the formula in the tap, yank the version on crates.io, and release a fixed version with a higher number. By then the first token is revoked and you are signed out, so to yank, make a new token that is allowed to yank and run `cargo login`, then `cargo yank precedent --version <version>`, then `cargo logout` and revoke the token.

## Changing the release setup

- The settings are in `dist-workspace.toml` and `Cargo.toml`. After a change, run `dist generate` with the dist version named there. Never edit `release.yml` by hand. CI fails when it is out of date.
- To get dist, download it from its release page into a folder of its own and check it against the `.sha256` file beside it.
- To move to a newer dist, change `cargo-dist-version`, and the address and checksum in `.github/workflows/ci.yml`.
- To start releases from a pushed tag instead of the form, take `dispatch-releases` out of `dist-workspace.toml` and run `dist generate`. First add a rule on GitHub so only the maintainer can create version tags. `tests/release.rs` expects the form, so change it too.
- `.leak-allow` holds one line: the public bot address dist writes into `release.yml`.
- An archive built on your own machine holds your home folder's path. Never upload one. Release only what GitHub builds.

Two things dist writes into `release.yml` that can't be changed by hand: the release jobs download dist's install script and run it without checking a checksum, and the crates.io job is handed all the repo's secrets. That is why the tap token must reach the tap and nothing else. Any other secret you add to this repo reaches that job too.
