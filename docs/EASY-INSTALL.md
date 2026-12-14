# Put Folio on your Surface Duo 2

Step by step. You do not need to know how any of it works: you copy a line,
paste it, press Enter, and check that you see what the guide says you see.

Set aside about an hour. Most of it is downloading and waiting.

> **Stop and read this box first.**
>
> - **Everything on the phone is erased.** Photos, messages, apps, all of it.
> - **Do not do this to your only phone.** Calls work only where the mobile
>   network still has 2G, and many have switched it off. Without it you cannot
>   call anyone, **emergency numbers included**.
> - **These do not work:** the fingerprint reader, paying by tapping the phone,
>   and most banking apps. The cameras take simple photos.
> - **Going back to Android is possible but not easy.** It means typing
>   longer commands ([RESTORE.md](RESTORE.md)).
> - **This is an experiment.** Folio runs on one phone, its maker's, and grew
>   there over time. Nobody has put this ready-made download on a freshly erased
>   phone yet. You would be the first.

## What you need

- A **Surface Duo 2**. The first Surface Duo does not work.
- A **computer with Linux**, with 15 GB of free space. This guide is written for
  Ubuntu 24.04. Windows and Mac do not work for this: borrow a Linux computer, or
  ask someone who has one to do it with you.
- A **USB-C cable that carries data**, not one that only charges.
- The phone charged to **more than 60 %**.

## Step 1: get the phone ready

On the phone, in Android:

1. Install every system update: **Settings > System > System updates**, until it
   finds no more. The last one Microsoft made is **2023.501.541**.
2. **Restart the phone once** after the last update. Do not skip this: Folio needs
   files that Android only finishes at that restart.
3. Copy everything you want to keep somewhere else: photos, documents, contacts.
   Check that it is really there.
4. In **Settings**, find **Build number** (under About) and tap it **seven times**.
   It says that you are now a developer.
5. In **Settings**, find **Developer options** and switch on **OEM unlocking** and
   **USB debugging**.

## Step 2: get the computer ready

1. Open this page and download **Folio-for-Surface-Duo-2.zip** (about 1 GB):
   **[Folio downloads](https://github.com/aethelbert/OpenDuo-Folio/releases)**.
   If the page is empty, there is no ready-made download yet, and you cannot go on
   with this guide.
2. Open the **Terminal** (Ctrl + Alt + T). This is where you paste the lines from
   now on. Paste with **Ctrl + Shift + V**, then press Enter.
3. Install the tools. It asks for your computer's password; nothing shows while
   you type it, that is normal.

   ```sh
   sudo apt install -y adb fastboot curl python3 xz-utils unzip
   ```

4. Unpack the download and go into its folder:

   ```sh
   cd ~/Downloads && unzip Folio-for-Surface-Duo-2.zip && cd folio
   ```

5. Let the computer talk to the phone:

   ```sh
   sudo sh udev-rules.sh
   ```

   You see `wrote /etc/udev/rules.d/51-surface-duo.rules`.

Keep this Terminal open. If you close it, open a new one and go back to the folder
with `cd ~/Downloads/folio`.

## Step 3: unlock the phone (this erases it)

1. Connect the phone to the computer with the cable. The phone asks **Allow USB
   debugging?** Tap **Allow**.
2. Check that the computer sees it:

   ```sh
   adb devices
   ```

   You see one line with letters and digits and the word `device`. If it says
   `unauthorized`, look at the phone and tap Allow. If it says `no permissions`,
   unplug the cable and plug it in again.

3. Restart the phone into its start-up menu:

   ```sh
   adb reboot bootloader
   ```

4. **This is the moment everything on the phone is erased.** When you are sure:

   ```sh
   fastboot flashing unlock
   ```

   The phone asks if you mean it. Choose yes with the **volume keys** and press
   **Power**.

The phone erases itself and starts Android as if it were new. From now on it shows
a warning about being unlocked at every start. That is normal. You do not need to
set Android up again.

## Step 4: put Folio on it

1. Bring the phone back to its start-up menu, with the buttons:
   - hold **Power** for about **20 seconds**, until the phone vibrates;
   - let go;
   - hold **only Volume Down** until the menu shows.

   Never hold both volume keys together.
2. With the cable connected, start the installer:

   ```sh
   bash install-openduo.sh --backup ~/duo2-backup
   ```

   It first saves the parts of your phone that exist nowhere else. Then it shows
   what it is going to do, and waits.
3. Type **yes** and press Enter.
4. Wait about **four minutes**. Do not touch the cable. You see
   `Done on this computer`.
5. Copy the folder **duo2-backup** from your home folder to a USB stick or another
   computer. You need it if you ever want Android back. **Never share it**: it holds
   your phone's own identity numbers.

## Step 5: the first start

The phone does this by itself, in about a minute and a half:

1. a picture, then a start screen;
2. "Setting up with your own firmware";
3. it restarts once;
4. Folio shows up: a page to write on, and the clock and your day beside it.

**Touch does nothing until the restart is over.** Leave the phone alone until you
see the page and the clock.

Then open **Settings** from the taskbar and set:

- **WiFi**;
- a PIN, under **Lock screen**. Until you do, anyone can open the phone;
- your time zone, under **Language and region**.

## Finding your way

| To | Do this |
|---|---|
| open an app | tap the launcher at the start of the taskbar |
| see notifications, brightness and the switches | tap the clock in the taskbar |
| see the open apps | swipe up from the bottom edge and hold |
| go back | swipe in from the outer edge of either screen |
| write | put the pen on the page |
| get the pen's tools | press the button on the side of the pen |

**Updates.** Settings > Updates brings Debian's fixes, the system underneath. New
versions of Folio do not come that way yet: for those you would download the new
zip and install again, which erases the phone.

## If something goes wrong

Nothing is written to the phone before you type **yes** in step 4. Up to there you
can stop at any time. (The erasing in step 3 is the phone's own doing.)

| What you see | What to do |
|---|---|
| `no permissions` | Do step 2, number 5 again. Unplug the phone, plug it in, try again. |
| `no Surface Duo 2 found` | Try another cable or another USB port. Bring the phone to its start-up menu again (step 4, number 1). |
| `the bootloader is locked` | Step 3 did not finish. Do it again. |
| The installer stopped in the middle | Run the same line again. It goes on where it was. |
| `run again with --reinstall` | Run `bash install-openduo.sh --backup ~/duo2-backup --reinstall` |
| A black screen, and nothing helps | Hold Power and Volume Down together for about 30 seconds. |
| Folio starts but touch does nothing, or only a start screen shows | The Android update in step 1 was probably not finished. Android has to go back on first: [RESTORE.md](RESTORE.md). |

Still stuck? [Ask here](https://github.com/aethelbert/OpenDuo-Folio/issues). Say
which step you are at and copy what the Terminal says. Do not send the
**duo2-backup** folder to anyone.

---

The long version, with what each step does and why, is
[INSTALL.md](INSTALL.md). It is OpenDuo's guide: Folio uses OpenDuo's installer and
stands on its work.
