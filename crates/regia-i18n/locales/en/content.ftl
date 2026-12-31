### Text written by others, as a view shows it (threat model §3.7): who wrote it, and what stands in for
### what is not shown. `$host` is an address in ASCII.

content-origin = { $origin ->
        [agent] Written by an agent
        [owner] Written by you
       *[unknown] Author unknown
    }
content-image = Image not shown ({ $host })
content-image-nohost = Image not shown
content-link-refused = { $reason ->
        [scheme] link not opened: not https
        [credentials] link not opened: it carries a password
        [too_long] link not opened: too long
       *[invalid] link not opened
    }

## A link that opens in the system's browser (#820). `$url` is its address and `$host` the host in it, as the core wrote
## them. The question is in the system's own window.
content-link-open = Open in the browser
content-link-open-url = Open in the browser: { $url }
content-link-failed = { $why ->
        [refused] The app doesn't open this address. Here it is, to copy:
       *[failed] The browser didn't open. Copy the address:
    }
content-link-busy = another link is waiting for your answer
content-link-confirm-title = Open this page?
content-link-confirm = This link opens a page on { $host }.

    Address: { $url }

    Open it in your browser?

content-truncated = Only the first { $limit } of this text are shown.
