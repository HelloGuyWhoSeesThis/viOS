# Tracker + GitHub rename to HelloGuyWhoSeesThis (2026-12-12)

Status: **renamed everywhere a maintainer can reach; one consolidation needs the tracker
operator.**

Reason: the GitHub account name `hamzaphone34861-ship-it` contained the user's real
name/email. The account was renamed to **HelloGuyWhoSeesThis** and the repo to
**https://github.com/HelloGuyWhoSeesThis/viOS** (private; the old URL redirects for the
owner).

## Done

| Item | Result | Evidence |
|---|---|---|
| GitHub account linked to tracker account id 53 | `github_login` is now `HelloGuyWhoSeesThis` | `fetch('/api/auth/me')` in the signed-in page: `{"id":53,"github_login":"HelloGuyWhoSeesThis","maintains":["vivo-v50-lite-5g"]}` |
| New fork entry | **fork 797** `HelloGuyWhoSeesThis/viOS`, `url` = new URL, `mode=native`, owner-approved claim #72, maintainer @HelloGuyWhoSeesThis | `repo-add HelloGuyWhoSeesThis/viOS --device vivo-v50-lite-5g` |
| Best result copied | same text as the old entry | `fork-sync --repo HelloGuyWhoSeesThis/viOS` |
| Lineage copied | `fork-of LittleStar-OuO/UniXNU-tb365fc` | `repo-lineage HelloGuyWhoSeesThis/viOS --base LittleStar-OuO/UniXNU-tb365fc --relation fork-of` |
| Device maintainer | shows **@HelloGuyWhoSeesThis** (API `maintainers: ["@HelloGuyWhoSeesThis"]`) | `/api/devices/vivo-v50-lite-5g` |
| Area sources | `gles` → gist under `HelloGuyWhoSeesThis`; `gpu` → new repo URL; `touch` → new commit URL (state and detail unchanged) | `status-get --device vivo-v50-lite-5g` |
| Old entry explained | fork 778 `notes` = "Pre-rename entry … tracked as fork 797 … needs an admin delete" | `PATCH /api/forks/778` |
| Tracker bug reported | issue #4 on the tracker repo | https://github.com/akshaynexus/iOSOnAnd/issues/4 |

Local collateral: the tracker token was backed up before any auth change
(`%USERPROFILE%\.config\iosonand\tokens.json.bak-20261212-153442`), and the agent
preferences were saved as `updates: ask`, `posts: ask`.

## The "Main repo" chip (a mistake, now undone)

`devices.main_fork_id` is the fork that carries the **Main repo** chip. On
`vivo-v50-lite-5g` it is **778**, set when the phone was created.

Detaching 778 from the phone (`DELETE /api/forks/778/devices?device=…`) made the chip
disappear, because the chip is drawn only for `fork.id === devices.main_fork_id`, and it
was not re-pointed. Re-attaching 778 (`repo-support hamzaphone34861-ship-it/viOS
vivo-v50-lite-5g --support claimed`) brought the chip back.

From the tracker source (`akshaynexus/iOSOnAnd`):

```ts
// src/lib/repos.ts — main_fork_id is only written when it is still NULL
const dev = await queryFirst<{ main_fork_id: number | null }>('SELECT main_fork_id FROM devices WHERE slug = ?', [updated.device_slug]);
if (dev && dev.main_fork_id == null) {
  await exec('UPDATE devices SET main_fork_id = ?, updated = ? WHERE slug = ?', [updated.id, now, updated.device_slug]);
}
```

```ts
// src/routes/api/devices.$slug.ts — the maintainer-editable fields
const PATCHABLE = { name, model, soc, repo_kind, status, best_result, notes };
```

So no maintainer-reachable call moves `main_fork_id`; `PATCH … {"main_fork_id":797}` is
`403`, and `--support primary` is admin-only.

Current phone page: **Repos 2** — fork 778 (`hamzaphone34861-ship-it/viOS`, **Main repo**,
notes point at 797) and fork 797 (`HelloGuyWhoSeesThis/viOS`).

## What a maintainer cannot change (verified against the running site *and* its source)

1. **Fork `repo` field.** `PATCH /api/forks/778` with
   `{"repo":"HelloGuyWhoSeesThis/viOS", ...}` answers `200` and bumps `updated`, but `repo`
   stays `hamzaphone34861-ship-it/viOS`. The Edit dialog exposes only **Branch, URL,
   Best result, Verified, Mode, Notes**.
2. **Fork deletion.** `DELETE /api/forks/778` → `403 {"error":"admin required"}`; a probe on
   a non-existent id returned the same, so it is the role, not the row.
3. **`main_fork_id`.** Not in `PATCHABLE`, not in `DeviceWrite`; set once when it is `NULL`.
4. **Account display name.** Still `hamzaphone34861-ship-it` on `/profile` and
   `/u/HelloGuyWhoSeesThis`. OAuth updated `github_login` only.
5. **Historical rows.** *"Added with the claim of hamzaphone34861-ship-it/viOS."*, the
   Claims entry *"maintainer of … (repo claim #50)"*, and old changelog actor names.

## Open items for the tracker operator

- Delete **fork 778** (duplicate row for the same GitHub repo, now named
  `HelloGuyWhoSeesThis/viOS`).
- Set `devices.main_fork_id = 797` so the **Main repo** chip sits on the current row.
- Optional: set the account display name to `HelloGuyWhoSeesThis`.

Tracked as https://github.com/akshaynexus/iOSOnAnd/issues/4.

## Caveat on the area sources

`gpu` and `touch` cite the new repo URLs, but the repo is private, so those two links
answer 404 for everyone except the owner. They were already unopenable before the rename.
Making them public would need a public document to cite first.
