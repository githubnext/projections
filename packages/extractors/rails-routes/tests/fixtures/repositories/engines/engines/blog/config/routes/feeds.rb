get "feed", to: "feeds#show", defaults: { format: "atom" }
get "sitemap.xml", to: "sitemaps#show", format: false
