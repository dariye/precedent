# Releasing

A release starts from a form on GitHub's Actions page. Pushing a tag does nothing. The form builds precedent for Mac and Linux, makes the GitHub release, updates the Homebrew formula and, once it is set up, publishes to crates.io.

The first release, 0.1.0, went out on 2026-12-26, so start from "Later releases" below. The steps before it are kept as the record.

Steps marked **maintainer** are done by hand, by the person who owns the repo. Steps marked **automatic** happen on their own. Steps 1, 2, 4, 5, 6, 10 and 11 need the maintainer's own GitHub or crates.io account: they change account or repo settings, make a repo or a token, or publish to crates.io. Step 7 publishes, so it needs the maintainer's yes, whoever starts it.

## Once, before the first release

| # | Step | Who | Undo |
|---|---|---|---|
| 1 | In GitHub's email settings, turn on "Keep my email addresses private", before the next merge | maintainer | Turn it off again |
| 2 | Check that the crates.io name is still free, then make the repo public | maintainer | It can be made private again, but copies others made stay. Stars and watchers are lost |
| 3 | On the Actions page, run the Release workflow from `main` and leave the tag as `dry-run`. Wait for four green builds | maintainer | Nothing to undo |
| 4 | Create a public repo named `homebrew-tap`, with a README | maintainer | Delete it |
| 5 | Create a token for the tap and save it as the secret `HOMEBREW_TAP_TOKEN` in this repo, not the tap (Settings, Secrets and variables, Actions) | maintainer | Revoke the token and delete the secret |
| 6 | Sign in to crates.io and confirm an email address there | maintainer | Nothing to undo |

About step 2: the name on crates.io isn't reserved. `curl -sS -A precedent-release -o /dev/null -w '%{http_code}\n' https://index.crates.io/pr/ec/precedent` prints 404 while it is free. If someone has taken it, stop and choose another name.

Anyone with write access, agents included, can start a real release from the form, from any branch. Before going public, limit that if your GitHub plan allows it: look under Settings, Actions, Policies for "workflow execution protections". GitHub's docs name no plan for it, and it can't stop an agent signed in as you.

After going public, check that the README's logo and badges load without signing in. The crates.io badge shows nothing useful until step 10. Then upload `assets/link-preview.png` by hand, under the repo's Settings, General, Social preview. **Maintainer.** It can be changed or removed later.

About step 3: do the dry run again here, in the public repo. The form only appears once `release.yml` is on `main`. `dry-run` builds all four targets on GitHub and publishes nothing.

About step 4: the tap needs its README, because the release checks the repo out and an empty repo has nothing to check out.

About step 5: the token must be for the tap only. dist passes every secret of this repo to the crates.io job, so that job can read this token too, and a wider token would give it more than it should ever have. Make a fine-grained token for `homebrew-tap` only, with Contents set to read and write. Give it an end date and note the date somewhere you will see it. Don't use a classic token with the `repo` scope, which can write to every repo you have.

## The first release

| # | Step | Who | Undo |
|---|---|---|---|
| 7 | Run the name check from step 2 again. If it doesn't print 404, don't release. Check that `CHANGELOG.md` on `main` has today's date under 0.1.0, and correct it in a pull request first if it doesn't. Check that `gh repo view <owner>/homebrew-tap` and `gh secret list` show the tap and the secret. Then run the Release workflow from `main` with the tag `v0.1.0` | maintainer | Delete the release and the tag. Downloads already made stay with whoever made them |
| 8 | Four builds, the GitHub release, the Homebrew formula | automatic | Revert the commit in the tap |
| 9 | On a clean machine, try the install script, Homebrew and mise, then `precedent init` and `precedent check`. Then try the workflow in `docs/setup.md` in a repo | maintainer | Nothing to undo |
| 10 | Publish the first version to crates.io by hand (below) | maintainer | **Can't be undone.** `cargo yank` only stops new projects picking it up |
| 11 | On crates.io, add this repo as a trusted publisher, then turn off publishing with tokens | maintainer | Turn it back on |

Run step 7 right after checking: a missing tap or secret is only found after the release is already out. If only the Homebrew job failed, fix the tap or the token, then choose "Re-run failed jobs". Don't start a new release.

Do steps 7 to 10 on the same day. Until step 10, someone else can take the name the README tells people to install.

crates.io comes last because it is the one step that can't be taken back. The release run skips it with a notice, since crates.io can only be told to trust this repo after the first version exists.

About step 10: the README on crates.io can never be changed for a version, and its logo and its links to `docs/` work only while the repo is public.

For step 10, make a token on crates.io that lasts one day and can only publish new crates. Then, from the released code:

```
git fetch --tags
git switch --detach v0.1.0
cargo login
cargo publish --locked
cargo logout
git switch main
```

Revoke the token on crates.io. Then, on a clean machine, run `cargo install precedent --locked` and `precedent --version`, and check that the README on crates.io shows its pictures and that its links open.

For step 11, give crates.io the owner, the repo `precedent`, the workflow file `release.yml` and the environment `release`. It has to be `release.yml`, not `publish-crates.yml`, because crates.io checks the workflow that started the run. From then on crates.io needs no long-lived secret: each run gets a token that stops working when the job ends. To change a trusted publisher later, add the new one on crates.io before deleting the old.

## The skills.sh badge

The repo has to be public first. Once `https://skills.sh/b/dariye/precedent` shows a real result, not "resource not found", add the badge in a small pull request of its own: `[![skills.sh](https://skills.sh/b/dariye/precedent)](https://skills.sh/dariye/precedent)`.

## Later releases

Before step 1: if the rules, decisions or RFCs changed since the commit on the last line of `precedent/review.log`, run a fresh review first (the skill's `review`) and settle what it finds serious, or leave it as an open question (a line marked Proposed, or a decision bead). One review is enough for a release, even when settling its findings changes the rules. It isn't in CI: it needs a model, and the same text can give different findings.

1. Open a pull request that raises `version` in `Cargo.toml` and in the two places `skill/SKILL.md` names it, and run `cargo build` so `Cargo.lock` follows. A test fails when they disagree. Raise it in the mise line and the CI example's install address in `docs/setup.md` too. Add an entry for the version, with the release date, to `CHANGELOG.md`: it becomes the release notes, and nothing fails when it is missing. **Maintainer**, or an agent.
2. After it merges, check that the tap token hasn't expired. Then run the Release workflow from `main` with the matching tag, such as `v0.2.0`. A tag that doesn't match the version is refused. **Maintainer.**
3. The builds, the GitHub release, the Homebrew formula and crates.io. **Automatic.**

The release's files, the install script among them, are attested in the `host` job, which builds nothing. To check one, download it and run `gh attestation verify precedent-installer.sh --repo dariye/precedent`, with the file's name. Releases up to 0.1.1 have no attestations.

Publishing to crates.io is two jobs in `publish-crates.yml`. `verify` builds the crate, which runs its dependencies' code, and has no token. `publish` has the token and uploads without building (`--no-verify`). If a later step fails, "Re-run failed jobs" is safe: `publish` asks crates.io again and skips a version that is already there.

The `publish` job runs in GitHub's `release` environment, which only `main` may use. Once crates.io's trusted publisher names that environment too (step 11), only `publish`, run from `main`, can publish to crates.io: another branch can't enter the environment, and another job in `release.yml` with an identity token doesn't carry it. If the environment stops a release on GitHub, adjust its branch rule in the repo's settings and choose "Re-run failed jobs". If crates.io refuses the environment, add a trusted publisher without one before deleting the old one, choose "Re-run failed jobs", and put `release` back afterwards.

`npx skills add` takes the skill from `main`, which can be newer than the released command. So when the skill needs something from a newer command, raise the version in that same change, and release it next (§24).

A version with a suffix, such as `0.2.0-rc.1`, is marked as a pre-release and goes to neither Homebrew nor crates.io.

If a release is bad: releases after 0.3.0 are locked on GitHub once published, so their files can't be added, changed or removed. The title, release notes, and pre-release and latest marks can still be edited. While a locked release exists, its tag can't be moved or deleted, and a ruleset on GitHub also stops every `v*` tag being moved or deleted. To pull a bad release, the maintainer deletes the GitHub release first, switches the tag ruleset off, deletes the tag, and switches the ruleset on again. Once a locked release is deleted, its tag name can never be used again in this repo, so a fix always gets a new version number. Then revert the formula in the tap, yank the bad version on crates.io, and release the new version. By then the first token is revoked and you are signed out, so to yank, make a new token that is allowed to yank and run `cargo login`, then `cargo yank precedent --version <version>`, then `cargo logout` and revoke the token.

## Changing the release setup

- The settings are in `dist-workspace.toml` and `Cargo.toml`. After a change, run `dist generate` with the dist version named there. Never edit `release.yml` by hand. CI fails when it is out of date.
- To get dist, download it from its release page into a folder of its own and check it against the `.sha256` file beside it.
- To move to a newer dist, change `cargo-dist-version`, and the address and checksum in `.github/workflows/ci.yml`.
- From outside this repo, only GitHub's own actions and `rust-lang/crates-io-auth-action` are allowed to run, and every action must be pinned to a full commit hash. If a newer dist or workflow change brings in another action, allow it in the repo's Actions settings first.
- Running the Release workflow from `main` with `dry-run` tries the workflow files, the allowed-actions rules and the four builds. It skips `host` and both publish jobs, so locked releases, the `release` environment and publishing to crates.io are only proven on the next real release.
- To start releases from a pushed tag instead of the form, take `dispatch-releases` out of `dist-workspace.toml` and run `dist generate`. First add a rule on GitHub so only the maintainer can create version tags. `tests/release.rs` expects the form, so change it too.
- `.leak-allow` holds one line: the public bot address dist writes into `release.yml`.
- An archive built on your own machine holds your home folder's path. Never upload one. Release only what GitHub builds.

Two things dist writes into `release.yml` that can't be changed by hand: the release jobs download dist's install script and run it without checking a checksum, and the crates.io job is handed all the repo's secrets. That is why the tap token must reach the tap and nothing else. Any other secret you add to this repo reaches that job too.
