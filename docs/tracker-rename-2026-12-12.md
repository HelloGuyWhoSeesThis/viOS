# Tracker + GitHub rename to HelloGuyWhoSeesThis (2026-12-12)

Status: **partly done; one cleanup needs a tracker admin.**

Reason: the GitHub account name `hamzaphone34861-ship-it` contained the user's real name/email.
The account was renamed to **HelloGuyWhoSeesThis** and the repo to
**https://github.com/HelloGuyWhoSeesThis/viOS** (private; the old URL redirects for the owner).
This document records the tracker rename, what a maintainer can change, and what is left.

## Done

| Item | Result | Evidence |
|---|---|---|
| GitHub account linked to tracker account id 53 | `github_login` is now `HelloGuyWhoSeesThis` | `fetch('/api/auth/me')` in the signed-in page returned `{"id":53,"github_login":"HelloGuyWhoSeesThis","maintains":["vivo-v50-lite-5g"]}` |
| New fork entry | **fork 797** `HelloGuyWhoSeesThis/viOS`, `url` = new URL, `mode=native`, owner-approved claim #72, maintainer @HelloGuyWhoSeesThis | `repo-add HelloGuyWhoSeesThis/viOS --device vivo-v50-lite-5g` |
| Best result copied | same text as the old entry | `fork-sync --repo HelloGuyWhoSeesThis/viOS` |
| Lineage copied | `fork-of LittleStar-OuO/UniXNU-tb365fc` | `repo-lineage HelloGuyWhoSeesThis/viOS --base LittleStar-OuO/UniXNU-tb365fc --relation fork-of` |
| Device maintainer | shows **@HelloGuyWhoSeesThis** | device page text after the GitHub link |
| Area sources | `gles` → gist under `HelloGuyWhoSeesThis`; `gpu` → new repo URL; `touch` → new commit URL (state and detail unchanged) | `status-get --device vivo-v50-lite-5g` |
| Old entry explained | fork 778 `notes` = "Pre-rename entry … tracked as fork 797 … needs an admin delete" | `PATCH /api/forks/778` |
| Old entry detached from the phone | `DELETE /api/forks/778/devices?device=vivo-v50-lite-5g` (maintainer may remove a claimed row); the device page now reads **Repos 1** and lists only `HelloGuyWhoSeesThis/viOS` | device page text after the call |

Local collateral: the tracker token was backed up before any auth change
(`%USERPROFILE%\.config\iosonand\tokens.json.bak-20261212-153442`), and the
agent preferences were saved as `updates: ask`, `posts: ask`.

## What a maintainer cannot change (verified, not assumed)

1. **Fork `repo` field.** `PATCH /api/forks/778` with
   `{"repo":"HelloGuyWhoSeesThis/viOS", ...}` answers `200` and bumps `updated`, but `repo`
   stays `hamzaphone34861-ship-it/viOS`. The site's Edit dialog exposes only
   **Branch, URL, Best result, Verified, Mode, Notes** — no repo field.
2. **Fork deletion.** `DELETE /api/forks/778` → `403 {"error":"admin required"}`.
   A permission probe against a non-existent id (`/api/forks/999999`) returned the same
   `admin required`, so the refusal is the role, not the row.
3. **Account display name.** It is still `hamzaphone34861-ship-it` (heading on
   `/profile` and `/u/HelloGuyWhoSeesThis`). OAuth updated `github_login` only; there is
   no profile field and no endpoint.
4. **Historical rows.** The device page line *"Added with the claim of
   hamzaphone34861-ship-it/viOS."* and claim #50 keep the old repo string.

Because of (1) and (2) the device page listed **two repo cards** before the cleanup step:
the old `hamzaphone34861-ship-it/viOS` (fork 778) and the new `HelloGuyWhoSeesThis/viOS`
(fork 797). Removing fork 778's claimed device row detached the old card, so the phone page
now lists one repo. Fork 778 still exists as an orphan repo row with the old name.

Still visible with the old name (all inside the founding claim #50, no maintainer edit):

- the device line *"Added with the claim of hamzaphone34861-ship-it/viOS."*
- the Claims list entry *"maintainer of hamzaphone34861-ship-it/viOS (repo claim #50)"*
- the account display name `hamzaphone34861-ship-it` on `/profile` and `/u/HelloGuyWhoSeesThis`

## Open items for a tracker admin

- Delete **fork 778** (duplicate; superseded by fork 797, which already has the device
  support, the lineage row and the best result).
- Optional: set the account display name to `HelloGuyWhoSeesThis`.

Ready-to-send request:

```text
Hi, I renamed my GitHub account and repo to HelloGuyWhoSeesThis/viOS.
On the tracker, device vivo-v50-lite-5g now tracks the repo as fork 797
(HelloGuyWhoSeesThis/viOS). The pre-rename entry fork 778 still exists as an orphan repo
row named "hamzaphone34861-ship-it/viOS": a maintainer cannot rename a fork's repo field
(PATCH ignores it, the Edit dialog has no repo field) and DELETE /api/forks/778 answers
403 admin required. I already removed its device support row, so the phone page lists one
repo.

Please delete fork 778 and set my account display name to HelloGuyWhoSeesThis (the login is
already correct). The lines "Added with the claim of hamzaphone34861-ship-it/viOS." and
"maintainer of hamzaphone34861-ship-it/viOS (repo claim #50)" come from claim #50, which I
cannot edit.
```

## Caveat on the area sources

`gpu` and `touch` cite the new repo URLs, but the repo is private, so those two links
still answer 404 for everyone except the owner. They were already unopenable before the
rename. Pointing them at a public document would need a public doc to exist first.
