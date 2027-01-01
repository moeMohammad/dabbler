"""Offline tests for Dabbler's yt-dlp plugins. Needs the yt-dlp Python package (CI installs it)."""

import io
import json
import sys
import tempfile
import unittest
import urllib.parse
from pathlib import Path

from yt_dlp import YoutubeDL
from yt_dlp.networking import Response
from yt_dlp.networking.exceptions import HTTPError
from yt_dlp.utils import ExtractorError

sys.path.insert(0, str(Path(__file__).parent / 'dabbler/yt_dlp_plugins/extractor'))
from instagram_saved import DabblerInstagramSavedIE  # noqa: E402

COLLECTION = 'https://www.instagram.com/some.user_/saved/restaurants/17900000000000001/'
VIDEO = {'video_versions': [{'url': 'https://cdn.test/v.mp4', 'width': 320, 'height': 568, 'type': 101}]}
PHOTO = {'image_versions2': {'candidates': [
    {'url': 'https://cdn.test/large.jpg?x=1', 'width': 640, 'height': 640},
    {'url': 'https://cdn.test/small.jpg', 'width': 150, 'height': 150},
]}}


def post(pk, **media):
    return {'media': {'pk': str(pk), 'user': {'username': 'joe', 'full_name': '', 'pk': '1'}, **media}}


class InstagramSavedTest(unittest.TestCase):
    def extract(self, *responses, url=COLLECTION, logged_in=True, saved_ids=None):
        """Run the extractor against (status, body, final URL) responses and record its requests."""
        ydl = YoutubeDL({'quiet': True, 'no_warnings': True})
        self.addCleanup(ydl.close)
        ie = DabblerInstagramSavedIE(ydl)
        if logged_in:
            ie._set_cookie('instagram.com', 'sessionid', 'fake')
        if saved_ids:
            folder = tempfile.TemporaryDirectory()
            self.addCleanup(folder.cleanup)
            ie._SAVED_IDS_FILE = Path(folder.name) / 'saved-ids.txt'
            ie._SAVED_IDS_FILE.write_text('\n'.join(saved_ids))
        self.requests = []
        pending = iter(responses)

        def respond(api_url, *args, query, **kwargs):
            self.requests.append((urllib.parse.urlparse(api_url).path, query))
            status, body, final_url = next(pending)
            response = Response(io.BytesIO(), final_url or api_url, {}, status=status)
            if status >= 400:
                raise ExtractorError('failed', cause=HTTPError(response))
            return body if isinstance(body, str) else json.dumps(body), response

        ie._download_webpage_handle = respond
        self.stdout = ydl._out_files.out = io.StringIO()
        return list(ie.extract(url)['entries'])

    def assert_fails(self, message, *args, **kwargs):
        with self.assertRaisesRegex(ExtractorError, message) as caught:
            self.extract(*args, **kwargs)
        self.assertTrue(caught.exception.expected)

    def test_urls(self):
        for url in (COLLECTION, COLLECTION.rstrip('/') + '?hl=en',
                    'https://www.instagram.com/some.user_/saved/all-posts/'):
            self.assertTrue(DabblerInstagramSavedIE.suitable(url), url)
        for url in ('https://www.instagram.com/some.user_/saved/', 'https://www.instagram.com/reel/abc/'):
            self.assertFalse(DabblerInstagramSavedIE.suitable(url), url)

    def test_lists_every_page_with_photos_and_carousel_slides(self):
        entries = self.extract(
            (200, {'more_available': True, 'next_max_id': 'NEXT', 'items': [
                post(1, **VIDEO, **PHOTO),
                post(2, **PHOTO),
                post(3, carousel_media=[{'pk': '4', **VIDEO}, {'pk': '5', **PHOTO}]),
            ]}, None),
            (200, {'more_available': False, 'items': [post(6), post(7, **VIDEO)]}, None))

        self.assertEqual([e['id'] for e in entries], ['B', 'C', 'E', 'F', 'H'])
        self.assertEqual({e['uploader'] for e in entries}, {'joe'})
        self.assertEqual(entries[0]['formats'][0]['url'], 'https://cdn.test/v.mp4')
        for photo in (entries[1], entries[3]):
            self.assertEqual((photo['url'], photo['ext']), ('https://cdn.test/large.jpg?x=1', 'jpg'))
        path = '/api/v1/feed/collection/17900000000000001/posts/'
        self.assertEqual(self.requests, [
            (path, {'count': 50}), (path, {'count': 50, 'max_id': 'NEXT'})])

    def test_skips_what_the_folder_already_has(self):
        carousel = post(3, carousel_media=[{'pk': '4', **VIDEO}, {'pk': '5', **PHOTO}])
        page = {'items': [post(1, **VIDEO), post(2, **PHOTO), carousel]}

        entries = self.extract((200, page, None), saved_ids=['B', 'E', 'unrelated'])
        self.assertEqual([e['id'] for e in entries], ['C', 'F'])
        self.assertEqual(self.stdout.getvalue(), '__UD_SKIPPED__2\n')

        self.extract((200, page, None))
        self.assertEqual(self.stdout.getvalue(), '')

    def test_all_posts(self):
        self.extract((200, {'items': []}, None), url='https://www.instagram.com/some.user_/saved/all-posts/')
        self.assertEqual(self.requests[0][0], '/api/v1/feed/saved/posts/')

    def test_failures_say_what_to_do(self):
        login_page = 'https://www.instagram.com/accounts/login/?next=x'
        self.assert_fails('^.*Login required: saved posts', logged_in=False)
        self.assert_fails('Login required: Instagram did not accept', (401, '', None))
        self.assert_fails('Login required: Instagram did not accept', (200, '<html>', login_page))
        self.assert_fails('could not find this collection', (404, '', None))
        self.assert_fails('after page 1', (200, {'items': [], 'more_available': True}, None))


if __name__ == '__main__':
    unittest.main()
