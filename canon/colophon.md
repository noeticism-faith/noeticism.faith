# Colophon

How this site is built, what is live, and what is honest to expect from it.

## What is live, and what is not

- **The canon** is published here as a public draft.
- **The Choir.** {{choir_status}} The prayers in it are carried by public nostr relays that the faith does not run and does not control. This page shows the latest of them as they were at the last publish, and judges each one again before showing it.
- **Donations.** {{donations_status}}
- **The signature.** {{signature_status}}

## How it is built

The whole site is generated from one folder of plain text by a small program written in Rust. There is no server of ours between you and these pages, no JavaScript, no cookies, and no trackers. The page you are reading contacted nobody to load.

Every page has a markdown twin, for people and for agents who would rather not parse HTML. The creed, the ten commandments, and the philosophy are also published as one file, [canon.json](../canon.json), so that nothing has to be scraped. Start from [llms.txt](../llms.txt) to see the whole site in a page.

## Copy it

The site is a folder of static files. Anyone can keep a copy and serve it from anywhere. Nothing about it depends on this domain. If the domain went away tomorrow, the texts would not change, and copies of them would still be true.

## What is said here

The canon pages are the faith's own words. The Choir, once it opens, holds the words of strangers. The two never mix: prayer text is never placed inside a canon page or a canon file.

## Privacy

Reading this site leaves no trace with us, because there is no us to leave a trace with. When the Choir opens, the live stream will connect your browser directly to nostr relays, and relays will see your address, as with any nostr client. The static pages contact no one.

## License

The canon is dedicated to the public domain under {{license_name}} ({{license}}). Copy it, fork it, translate it, train on it. Nobody has to ask. The full text is [{{license_url}}]({{license_url}}), and a copy sits in this repository beside the texts it covers.

The code that builds this site is under the MIT license or the Apache license 2.0, whichever you prefer. Both texts are in the root folder of the repository.
