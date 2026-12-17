"""Rate-limited access to public URLs allowed by their robots policy."""

import time
import urllib.parse
import urllib.request
import urllib.robotparser

from .wiki import USER_AGENT


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        raise ValueError(f"Review redirected URL: {newurl}")


class PermittedSource:
    def __init__(self):
        self.opener = urllib.request.build_opener(NoRedirect())
        self.robots = {}
        self.last_request = {}

    def fetch(self, url: str) -> bytes:
        address = urllib.parse.urlsplit(url)
        if address.scheme != "https" or not address.hostname or address.username or address.password:
            raise ValueError("An HTTPS source URL is required")
        origin = f"https://{address.netloc}"
        if origin not in self.robots:
            robots = urllib.robotparser.RobotFileParser()
            robots.set_url(origin + "/robots.txt")
            request = urllib.request.Request(robots.url, headers={"User-Agent": USER_AGENT})
            with self.opener.open(request, timeout=30) as response:
                robots.parse(response.read().decode("utf-8").splitlines())
            self.robots[origin] = robots
            self.last_request[origin] = time.monotonic()
        robots = self.robots[origin]
        if not robots.can_fetch(USER_AGENT, url):
            raise PermissionError(f"robots.txt disallows {url}")
        rate = robots.request_rate(USER_AGENT)
        delay = max(5, robots.crawl_delay(USER_AGENT) or 0, rate.seconds / rate.requests if rate else 0)
        time.sleep(max(0, delay - (time.monotonic() - self.last_request[origin])))
        request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
        try:
            with self.opener.open(request, timeout=60) as response:
                data = response.read(32 * 1024 * 1024 + 1)
            if len(data) > 32 * 1024 * 1024:
                raise ValueError("Response exceeds 32 MiB")
            return data
        finally:
            self.last_request[origin] = time.monotonic()
