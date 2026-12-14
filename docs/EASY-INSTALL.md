# Put Folio on your Surface Duo 2

One script does nearly everything. You run it on a computer, it tells you what it
is doing, and it says when you have to do something on the phone. You do not need
to know how any of it works.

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
>   phone yet, and the script has only been tried with a pretend one. You would be
>   the first.

## What you need

- A **Surface Duo 2**. The first Surface Duo does not work.
- Its **last Android update, 2023.501.541**. On the phone: Settings > System >
  System updates, until it finds no more.
- A battery **above 60 %**.
- A **computer with Linux** (an ordinary 64-bit PC; Ubuntu 24.04, for example) with
  **15 GB free**, and more if you want to copy your photos. Windows, Mac and Linux
  inside Windows do not work for this: borrow a Linux computer, or ask someone who
  has one to do it with you.
- A **USB-C cable that carries data**, not one that only charges.

You do not have to check any of this by hand. The script can look for you, without
changing anything (below).

## Step 1: get the script

Open the **Terminal** (on Ubuntu: Ctrl + Alt + T). Paste this line with
**Ctrl + Shift + V** and press Enter:

```sh
wget -O install-folio.sh https://raw.githubusercontent.com/aethelbert/OpenDuo-Folio/main/scripts/install-folio.sh
```

## Step 2: look first

This only looks. It installs, downloads and changes nothing:

```sh
bash install-folio.sh --check
```

It lists what is ready (`ok`) and what is not (`--`), and what to do about it.

## Step 3: go

```sh
bash install-folio.sh
```

The script now:

1. installs the tools it needs (it asks for your computer's password; nothing shows
   while you type it, that is normal);
2. downloads Folio, about 1 GB, and checks it;
3. finds the phone and checks its version and battery;
4. offers to copy your photos, files, contacts and messages to the computer;
5. unlocks the phone, **which erases it**, after you type `ERASE`;
6. saves the parts of your phone that exist nowhere else;
7. puts Folio on it, after you type `yes`, and restarts it.

You can stop at any time with **Ctrl + C** and run the same line again later. It
goes on where it was.

## What only you can do

The script tells you when. Here it is all together:

| When | On the phone |
|---|---|
| at the start | In **Settings**, find **Build number** (under About) and tap it **seven times**. Then in **Developer options** switch on **OEM unlocking** and **USB debugging**. |
| after you connect the cable | **Allow USB debugging?** Tap **Allow**. |
| after you type `ERASE` | Choose to unlock with the **volume buttons**, then press **Power**. |
| after the phone is erased | Do not set up Android. Hold **Power** for about **20 seconds**, until the phone vibrates. Let go. Then hold **only Volume Down** until a menu shows. Never hold both volume buttons together. |

From then on the phone shows a warning about being unlocked at every start. That is
normal.

## The first start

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

**One thing left on the computer:** copy the folder `phone-backup`, in
**Folio-for-Surface-Duo-2** in your home folder, to a USB stick or another computer.
You need it if you ever want Android back. **Never share it**: it holds your phone's
own identity numbers.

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
versions of Folio do not come that way yet: for those you run the script again with
`--reinstall`, which erases the phone.

## If something goes wrong

Nothing on the phone changes before you type `ERASE`.

| What you see | What to do |
|---|---|
| The script stopped | It says why. Do that, then run the same line again. |
| It does not find the phone | Try another cable or another USB port. Unplug the phone, plug it in again. |
| `there is no ready-made download of Folio yet` | Then you cannot go on with this guide yet. It will appear under [Releases](https://github.com/aethelbert/OpenDuo-Folio/releases). |
| `run again with --reinstall` | The phone has Folio or OpenDuo already. Run `bash install-folio.sh --reinstall` |
| A black screen, and nothing helps | Hold Power and Volume Down together for about 30 seconds. |
| Folio starts but touch does nothing, or only a start screen shows | Android's last update was probably not finished. Android has to go back on first: [RESTORE.md](RESTORE.md). |

Still stuck? [Ask here](https://github.com/aethelbert/OpenDuo-Folio/issues). Say
where it stopped and copy what the Terminal says. Do not send the **phone-backup**
folder to anyone.

---

The long version, with what each step does and why, is
[INSTALL.md](INSTALL.md). It is OpenDuo's guide: Folio uses OpenDuo's installer and
stands on its work.
