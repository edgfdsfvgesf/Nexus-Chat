# Makes the app's pages work from a folder of the website: "/js/main.js" becomes "js/main.js".
s#(["'`])/(api|brand|css|js|sounds)#\1\2#g
