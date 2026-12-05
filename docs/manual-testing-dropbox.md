# Manual Testing Checklist: Dropbox

Dropbox does not provide a local emulator, so Dropbox operations are verified
manually against a real Dropbox app.

## 1. Create a Dropbox App

1. Open the [Dropbox App Console](https://www.dropbox.com/developers/apps) and click **Create app**.
2. Choose **Scoped access**.
3. Choose **App folder** (safest for testing; isolates files under `/Apps/<app-name>`) or **Full Dropbox**.
4. Give the app a name and create it.
5. Open the **Permissions** tab and enable:
   - `files.metadata.read`
   - `files.content.read`
   - `files.content.write`
   Click **Submit** to save the scopes.
6. Open the **Settings** tab and note the **App key** and **App secret**.

## 2. Configure with `mydal init`

1. Run:
   ```sh
   mydal init
   ```
2. Select `dropbox`.
3. Choose a storage name (e.g. `mydropbox`).
4. Enter your **App key** and **App secret**.
5. Choose **Authorize in browser now (recommended)**:
   - Approve the app in the browser.
   - Paste the displayed authorization code back into `mydal`.
6. Save to a secret config file (e.g. `mydal.dropbox.toml` in the project directory or under `~/.config/mydal/`).
7. Accept the connectivity check and confirm it prints `Connectivity check succeeded for 'mydropbox'.`.

## 3. Re-running `mydal mydropbox auth`

1. Verify standalone token renewal works:
   ```sh
   mydal mydropbox auth
   ```
2. Complete the browser prompt and paste the new code.
3. Confirm `mydal.dropbox.toml` still contains your comments/other entries with the updated `refresh_token`, and the connectivity check passes.

## 4. CRUD Smoke Test

```sh
# Create a local sample file
printf 'hello dropbox\n' > /tmp/mydal-dbx-test.txt

# Upload
mydal mydropbox upload /tmp/mydal-dbx-test.txt /mydal-test/hello.txt

# List
mydal mydropbox list /mydal-test/

# Download
mydal mydropbox download /mydal-test/hello.txt /tmp/mydal-dbx-downloaded.txt
diff -u /tmp/mydal-dbx-test.txt /tmp/mydal-dbx-downloaded.txt

# Overwrite guard (should fail without --force, succeed with --force)
mydal mydropbox download /mydal-test/hello.txt /tmp/mydal-dbx-downloaded.txt
mydal mydropbox download /mydal-test/hello.txt /tmp/mydal-dbx-downloaded.txt --force

# Delete and verify removal
mydal mydropbox delete /mydal-test/hello.txt
mydal mydropbox list /mydal-test/
```
