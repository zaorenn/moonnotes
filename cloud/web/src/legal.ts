// The privacy policy and terms of service.
// The privacy policy is final (end-to-end encryption, 0.2.8); the terms are still a draft:
// their wording needs the maintainer's review, contact addresses included.

export const UPDATED = "11 December 2026";

export const PRIVACY = `
<section id="en" lang="en">
<p>MoonNotes is a note app that keeps your notes as files on your computer. MoonNotes sync is an optional service that keeps the folders you choose the same on all your devices. This policy covers MoonNotes sync and this website (moonnotes.invalid). Using MoonNotes without signing in sends nothing to us.</p>

<h2>End-to-end encryption</h2>
<p>MoonNotes sync encrypts your folders on your own devices before anything leaves them, with keys that only your devices hold. We store and pass on data we cannot read.</p>
<ul>
  <li><strong>What is encrypted:</strong> the contents of your files, their names and paths, your folders' names, every earlier version, and the names of your devices as your other devices see them.</li>
  <li><strong>What we can still see:</strong> your account's email address and name, how much space you use, how many objects you store and when they change, each device's platform and MoonNotes version, and when it last synced. We need these to run the service and to protect it from abuse.</li>
  <li><strong>How:</strong> each folder has its own keys, kept by your account's devices and sealed to each of them with a hybrid of X25519 and ML-KEM-768 (resistant to future quantum computers). Files are encrypted with XChaCha20-Poly1305 and every change is signed with Ed25519. Your devices check one another through a signed list of the account's devices, so the service cannot add a device of its own. The design is public in MoonNotes's source code.</li>
  <li><strong>Folders synced before encryption</strong> are encrypted on your device the next time it syncs. Then their unencrypted copies and versions are deleted from the service right away, and from our backups within 35 days.</li>
</ul>

<h2>Getting your files back on a new device</h2>
<p>Because we don't have your keys, we can't open your files for you, and we can't reset access. A new device gets the keys in one of these ways:</p>
<ul>
  <li><strong>From another of your devices:</strong> tap Allow there, or scan the code it shows, and check that both show the same four digits.</li>
  <li><strong>From your phone's or computer's own sync:</strong> on Apple devices, iCloud Keychain; on Android, Google's Block Store, used only when your device has a screen lock, which makes it end-to-end encrypted by Google. Apple and Google cannot read it. What they keep can let in one device, and your other devices show that a device came in this way.</li>
  <li><strong>A recovery code</strong> (optional) that you can export from Settings › Sync and keep somewhere safe. Exporting a new one turns the previous one off.</li>
  <li><strong>A recovery password</strong> (optional, off by default). It is only as strong as the password you choose.</li>
</ul>
<p>If you lose every device, have no system sync and no recovery code or password, your synced files cannot be recovered by anyone, including us. The copies on your computers are unaffected.</p>

<h2>What we collect</h2>
<ul>
  <li><strong>Your sign-in:</strong> your email address and, when you sign in with Google or Apple, the name and profile picture they share. We never receive your Google or Apple password.</li>
  <li><strong>The folders you choose to sync,</strong> encrypted as above.</li>
  <li><strong>Your devices:</strong> each device's platform, MoonNotes version and when it last synced.</li>
  <li><strong>Usage:</strong> how much space your account uses, and counts of requests used to protect the service from abuse.</li>
  <li><strong>Account events:</strong> sign-ins, exports, restores and deletions, with the time. These never contain your files' contents or names.</li>
</ul>

<h2>What we use it for</h2>
<p>Only to sync your folders between your devices, to show you your account, to keep the service running and safe, and to answer you when you write to us. We don't sell your data, we don't show ads, and we don't use your files to train AI models or for any other purpose. We couldn't read your encrypted files even if asked to.</p>

<h2>Where it is stored</h2>
<p>On Cloudflare's network (Workers, Durable Objects, D1 and R2), which may store and serve data in several countries. Everything travels over TLS and is also encrypted at rest by Cloudflare, on top of the end-to-end encryption above. On the web, a browser you let in keeps its keys in that browser's storage, wrapped by a key the browser won't export; signing out removes them.</p>

<h2>How long we keep it</h2>
<ul>
  <li>Every version of your files from the last 30 days; from 30 days to a year, one version per hour; beyond a year, one per day.</li>
  <li>A folder you delete can be brought back for 30 days, then it is removed for good.</li>
  <li>When you delete your account, your sessions end at once and all your data is deleted within 24 hours. Copies in our backups expire within 35 days. We keep only a record that an account with that internal id was deleted, and when.</li>
  <li>An export is kept for 24 hours, then removed. The service can export only what it can read: encrypted folders are exported from your devices, which hold their files.</li>
</ul>

<h2>Who else is involved</h2>
<ul>
  <li><strong>Cloudflare</strong> hosts the service and this website.</li>
  <li><strong>Google</strong> and <strong>Apple</strong> handle signing in when you choose them, and keep the system-sync copy described above when your device uses it. Their own privacy policies cover what they do.</li>
</ul>
<p>We share nothing else with anyone, unless the law requires it, and then we can hand over only what we hold: encrypted data we cannot read.</p>

<h2>Your choices</h2>
<ul>
  <li><strong>Export:</strong> download your folders as a zip from Settings › Sync in <a href="/?settings=sync">MoonNotes</a>.</li>
  <li><strong>Remove a device</strong> from end-to-end encryption in Settings › Sync. The folders then get new keys that device never sees.</li>
  <li><strong>Delete</strong> a folder, or your whole account and all its data, from the same page.</li>
  <li><strong>Stop syncing</strong> at any time in MoonNotes's settings; the files on your computer stay.</li>
</ul>

<h2>Contact</h2>
<p>Questions or requests about your data: <a href="mailto:privacy@moonnotes.invalid">privacy@moonnotes.invalid</a>. If we change this policy in a way that matters, we will tell you in the app before the change takes effect.</p>
<p class="muted">Last updated ${UPDATED}.</p>
</section>
`;

export const TERMS = `
<p class="note warn">Draft for review. These terms will be final before MoonNotes sync leaves its closed beta.</p>
<p>These terms apply to MoonNotes sync, the optional service that syncs your MoonNotes folders between your devices, and to this website. By signing in you agree to them. The MoonNotes app itself is open-source software under its own license.</p>

<h2>A beta</h2>
<p>MoonNotes sync is in beta and free. It may change, be unavailable at times, or lose data; keep the copies MoonNotes leaves on your computers, and export what matters. We provide it "as is", without warranties of any kind, as far as the law allows. Each account gets 2 GB of space, including older versions, and the limits shown in the app.</p>

<h2>Your content</h2>
<p>Your files remain yours. They are end-to-end encrypted, so we can't read them; you give us only the permission needed to store, copy and send them to your devices so the service works. You are responsible for what you store and for having the right to store it.</p>

<h2>What you may not do</h2>
<ul>
  <li>Break the law or infringe others' rights with the service, including storing material that is illegal to possess.</li>
  <li>Use it to distribute files to others, as a file host or a content delivery network.</li>
  <li>Attack, overload, probe or work around the limits of the service, or access accounts that aren't yours.</li>
  <li>Create accounts automatically or in bulk.</li>
</ul>
<p>We may suspend or close an account that breaks these rules or puts the service or others at risk. When we can, we tell you first and give you the chance to export your data.</p>

<h2>Ending</h2>
<p>You can stop using the service and delete your account at any time from Settings › Sync in <a href="/?settings=sync">MoonNotes</a> (on your computer or on the web). If we ever shut the service down, we will give at least 60 days' notice so you can export everything.</p>

<h2>Liability</h2>
<p>As far as the law allows, we are not liable for indirect or consequential damages or for lost data, and our total liability is limited to the amount you paid us for the service in the past twelve months (nothing, during the free beta). Nothing in these terms limits rights you have under laws that can't be waived.</p>

<h2>Changes and contact</h2>
<p>We may update these terms; if a change matters, we will tell you in the app before it takes effect. Questions: <a href="mailto:hello@moonnotes.invalid">hello@moonnotes.invalid</a>. Abuse reports: <a href="mailto:abuse@moonnotes.invalid">abuse@moonnotes.invalid</a>.</p>
<p class="muted">Last updated ${UPDATED}.</p>
`;
