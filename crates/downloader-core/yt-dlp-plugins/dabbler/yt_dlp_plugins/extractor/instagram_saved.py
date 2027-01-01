"""yt-dlp extractor for Instagram saved collections, which yt-dlp itself does not support.

Dabbler hands this file to yt-dlp with --plugin-dirs, so it runs in yt-dlp's own interpreter and uses
the cookies yt-dlp already loaded. See docs/specs/DOWNLOAD_ENGINE.md §3.4.1.
"""

import itertools
from pathlib import Path

from yt_dlp.extractor.instagram import InstagramBaseIE
from yt_dlp.networking.exceptions import HTTPError
from yt_dlp.utils import ExtractorError, determine_ext, filter_dict, traverse_obj


class DabblerInstagramSavedIE(InstagramBaseIE):
    IE_NAME = 'instagram:saved'
    # Keep in sync with `is_instagram_saved` in engine/args.rs.
    _VALID_URL = r'https?://(?:(?:www|m)\.)?instagram\.com/[^/?#]+/saved/(?:(?P<all>all-posts)|(?P<name>[^/?#]+)/(?P<id>\d+))/?(?:[?#]|$)'
    _PAGE_SIZE = 50
    # IDs of the posts and slides already in the output folder, one per line. Written by engine/plugins.rs.
    _SAVED_IDS_FILE = Path(__file__).parents[2] / 'saved-ids.txt'

    def _real_extract(self, url):
        name, collection_id = self._match_valid_url(url).group('name', 'id')
        display_id = collection_id or 'all-posts'
        if not self._is_logged_in:
            raise ExtractorError(
                'Login required: saved posts are only visible to the account that saved them. '
                'Sign in to Instagram in the browser whose cookies you use, then retry', expected=True)

        feed = f'collection/{collection_id}' if collection_id else 'saved'
        return self.playlist_result(
            self._entries(f'{self._API_BASE_URL}/feed/{feed}/posts/', display_id),
            display_id, name or 'Saved posts')

    def _entries(self, api_url, display_id):
        saved_ids = set()
        if self._SAVED_IDS_FILE.is_file():
            saved_ids.update(self._SAVED_IDS_FILE.read_text(encoding='utf-8').split())
        skipped = 0
        cursor = None
        for page_num in itertools.count(1):
            page = self._download_page(api_url, display_id, page_num, cursor)
            for post in traverse_obj(page, ('items', ..., 'media', {dict})):
                for entry in self._post_entries(post):
                    if entry['id'] in saved_ids:
                        skipped += 1
                    else:
                        yield entry

            if not page.get('more_available'):
                break
            previous, cursor = cursor, page.get('next_max_id')
            if not cursor or cursor == previous:
                # Stopping quietly would pass off part of the collection as all of it.
                raise ExtractorError(
                    f'Instagram did not return the saved posts after page {page_num}', expected=True)

        if skipped:
            # Read by engine/progress.rs.
            self._downloader.to_stdout(f'__UD_SKIPPED__{skipped}')

    def _download_page(self, api_url, display_id, page_num, cursor):
        csrf_token = self._get_cookies(self._BASE_URL).get('csrftoken')
        try:
            content, urlh = self._download_webpage_handle(
                api_url, display_id, f'Downloading saved posts page {page_num}',
                'Unable to list the saved posts',
                impersonate=self._can_impersonate and self._is_web_app,
                query=filter_dict({'count': self._PAGE_SIZE, 'max_id': cursor}),
                headers=filter_dict({
                    **self._api_headers,
                    'X-CSRFToken': csrf_token.value if csrf_token else None,
                    'X-Requested-With': 'XMLHttpRequest',
                    'Referer': self._BASE_URL,
                }))
        except ExtractorError as e:
            if not isinstance(e.cause, HTTPError):
                raise
            if e.cause.status in (401, 403) or self._is_login_redirect(e.cause.response.url):
                self._raise_session_rejected()
            if e.cause.status in (400, 404):
                raise ExtractorError(
                    'Instagram could not find this collection. Check that the link is complete and that '
                    'your cookies belong to the account that owns it', expected=True)
            raise
        if self._is_login_redirect(urlh.url):
            self._raise_session_rejected()
        return self._parse_json(content, display_id)

    def _raise_session_rejected(self):
        raise ExtractorError(
            'Login required: Instagram did not accept your cookies. Sign in to Instagram in that '
            'browser again. If you are already signed in, wait a few minutes before retrying',
            expected=True)

    def _post_entries(self, post):
        product = self._extract_product(post, get_comments=False)
        # Listing carousel slides directly lets progress count every file.
        for entry in product.get('entries') or [product]:
            entry['uploader'] = entry.get('uploader') or entry.get('channel')
            if not entry.get('formats'):
                photo = max(
                    entry.get('thumbnails') or [], key=lambda t: t.get('width') or 0, default=None)
                if not photo:
                    self.report_warning('Skipping a saved post that is no longer available', entry.get('id'))
                    continue
                del entry['formats']
                entry.update({**photo, 'ext': determine_ext(photo['url'], 'jpg')})
                entry['title'] = f'Photo by {entry.get("channel") or entry["uploader"]}'
            yield entry
