// Project contact details and licensed-translation links shown in the app.
// Maintainers: fill in CONTACT before a release. Empty fields are hidden.

export const CONTACT = {
  email: '',   // e.g. a Proton Mail address (end-to-end encrypted with other Proton users)
  signal: '',  // Signal *username* (not a phone number), e.g. 'biblespeedreader.01'
  onion: '',   // contact form on a Tor onion service, e.g. 'http://<56 chars>.onion/contact'
  requests: '', // the onion site's request page, shown in 🐞 Report a bug, e.g. 'http://<56 chars>.onion/request.html'
};

/**
 * Copyrighted translations: none are offered until the publishers give
 * written permission. Each entry adds a daily reading (if `daily: true` and a relay is configured)
 * and/or a "get a copy" screen. Shape, for when permission arrives:
 *
 *   { id: 'xyz', abbr: 'XYZ', name: 'Example Translation', publisher: 'Example Publisher',
 *     buy: 'https://publisher.example/bibles/',
 *     free: { label: 'Read it free at publisher.example', url: 'https://publisher.example/' },
 *     daily: true }
 */
export const LICENSED = [];
