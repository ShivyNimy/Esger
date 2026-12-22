"""The ways people ask for each command. data.py fills the {slots} with random values.

A key is the commands a phrase means, in order: "OPEN app ; TYPE text" points OPEN at the {app}
slot and TYPE at the {text} slot, whatever order they appear in the sentence. "count" sets a repeat.
"""


def lines(block: str) -> list[str]:
    return [line.strip() for line in block.strip().splitlines() if line.strip()]


P: dict[str, list[str]] = {}

# -- opening, switching, closing ----------------------------------------------------------

P["OPEN app"] = lines("""
    open {app}
    launch {app}
    start {app}
    run {app}
    open up {app}
    fire up {app}
    bring up {app}
    load {app}
    boot up {app}
    start up {app}
    pull up {app}
    switch on {app}
    i want to use {app}
    i need {app}
    get me {app}
    open the {app} app
    open the {app} application
    launch the {app} app
    open my {app}
    {app} open
    open {app} app
    i wanna use {app}
    need {app} open
    let me use {app}
    can i get {app}
    open a {app}
    {app} kholo
    {app} khol do
    {app} khol de
    {app} open karo
    {app} chalu karo
    {app} start karo
    {app} chalao
""")
P["OPEN site"] = lines("""
    go to {site}
    open {site}
    take me to {site}
    visit {site}
    navigate to {site}
    head to {site}
    open the {site} website
    open {site} website
    go on {site}
    browse to {site}
    load {site}
    open {site} in the browser
    {site} kholo
    {site} open karo
    {site} pe jao
    {site} khol do
""")
P["OPEN domain"] = lines("""
    open {domain}
    go to {domain}
    visit {domain}
    take me to {domain}
    browse {domain}
    open the site {domain}
    open the website {domain}
    navigate to {domain}
    {domain} kholo
    {domain} open karo
""")
P["OPEN folder"] = lines("""
    open my {folder} folder
    open the {folder} folder
    open {folder}
    open my {folder}
    show me my {folder}
    go to my {folder}
    show my {folder} folder
    take me to {folder}
    open up my {folder}
    browse my {folder}
    show me the {folder} folder
    show me my {folder} folder
    go to the {folder} folder
    mera {folder} folder kholo
    {folder} folder dikhao
    {folder} folder kholo
""")
P["OPEN"] = lines("""
    open
    launch
    open something
    open an app
    open a program
    open a file
    start something
    can you open
    kuch kholo
""")
P["FOCUS window"] = lines("""
    switch to {window}
    switch to the {window} window
    go back to {window}
    go back to the {window} window
    bring {window} to the front
    focus {window}
    focus on {window}
    show the {window} window
    switch over to {window}
    jump to {window}
    back to {window}
    go to the {window} window
    activate {window}
    switch back to {window}
    {window} window pe jao
    {window} pe switch karo
""")
P["CLOSE window"] = lines("""
    close {window}
    close the {window} window
    close the {window} app
    close {window} app
    quit {window}
    exit {window}
    shut {window}
    kill {window}
    close down {window}
    shut down {window}
    terminate {window}
    end {window}
    close out of {window}
    {window} band karo
    {window} band kar do
    {window} close karo
    {window} hatao
    {window} bandh karo
""")
P["CLOSE_WINDOW"] = lines("""
    close this window
    close the window
    close this
    close it
    close this app
    close the app
    shut this window
    exit this
    quit this app
    close current window
    close the current window
    close the program
    close this program
    ise band karo
    window band karo
    isko band kar do
""")
P["CLOSE_TAB"] = lines("""
    close the tab
    close this tab
    close tab
    close the current tab
    shut this tab
    tab band karo
    ye tab band karo
""")
P["CLOSE_TAB count"] = lines("""
    close {count} tabs
    close the last {count} tabs
""")

# -- searching ---------------------------------------------------------------------------

P["GOOGLE query"] = lines("""
    google {query}
    search {query}
    search for {query}
    search the web for {query}
    search google for {query}
    look up {query}
    look for {query} on google
    google search {query}
    search {query} on google
    find {query} online
    can you google {query}
    look up {query} online
    check {query} online
    search online for {query}
    i want to search {query}
    find me {query} on the internet
    search the internet for {query}
    search up {query}
    google for {query}
    look {query} up
    find information about {query}
    google about {query}
    search about {query}
    {query} search karo
    google pe {query} search karo
    google par {query} search karo
    {query} google karo
    google pe {query} dhundo
    {query} ke baare me search karo
    {query} dhundo
""")
P["GOOGLE question"] = lines("""
    {question}
    {question}
    {question}
    google {question}
    search {question}
    can you tell me {question}
    tell me {question}
    i want to know {question}
""")
P["GOOGLE weather"] = lines("""
    {weather}
    google the {weather}
    check the {weather}
    what's the {weather}
    what is the {weather}
    show me the {weather}
    how's the {weather}
    tell me the {weather}
    search the {weather}
""")
P["GOOGLE"] = lines("""
    search
    google
    search something
    search the web
    google something
    look something up
    do a search
    kuch search karo
""")
P["YOUTUBE video"] = lines("""
    play {video} on youtube
    search youtube for {video}
    youtube {video}
    search {video} on youtube
    find {video} on youtube
    look up {video} on youtube
    play the song {video}
    play {video} song
    watch {video}
    watch {video} on youtube
    i want to watch {video}
    show me {video} videos
    open youtube and play {video}
    open youtube and search for {video}
    open youtube and search {video}
    youtube search {video}
    put on {video} on youtube
    play {video}
    play me {video}
    i want to listen to {video}
    youtube pe {video} chalao
    youtube pe {video} search karo
    youtube par {video} chalao
    {video} youtube pe chalao
    youtube pe {video} lagao
    {video} ka video dikhao
    {video} chalao youtube pe
""")
P["MAPS place"] = lines("""
    directions to {place}
    show me directions to {place}
    find {place} on maps
    find {place} on google maps
    show {place} on the map
    open maps and search {place}
    open google maps and search for {place}
    where is {place} on the map
    how do i get to {place}
    get directions to {place}
    search {place} in maps
    {place} on google maps
    map {place}
    take directions to {place}
    route to {place}
    {place} ka rasta dikhao
    maps pe {place} dikhao
""")
P["IMAGES thing"] = lines("""
    show me pictures of {thing}
    search images of {thing}
    find photos of {thing}
    image search {thing}
    google images {thing}
    pictures of {thing}
    show me images of {thing}
    find pictures of {thing}
    look up photos of {thing}
    search for {thing} images
    search {thing} photos
    i want to see pictures of {thing}
    {thing} ki photo dikhao
    {thing} ki pictures dikhao
""")

# -- typing ------------------------------------------------------------------------------

P["TYPE text"] = lines("""
    type {text}
    write {text}
    type in {text}
    enter {text}
    type out {text}
    input {text}
    write down {text}
    type this {text}
    type this: {text}
    write this: {text}
    can you type {text}
    write the following {text}
    write the words {text}
    type {text} here
    write {text} here
    write out {text}
    key in {text}
    {text} likho
    {text} type karo
    likho {text}
    yaha likho {text}
""")
P["TYPE"] = lines("""
    type
    write
    type something
    write something
    i want to type
    kuch likho
""")
P["OPEN app ; TYPE text"] = lines("""
    type {text} in {app}
    write {text} in {app}
    write {text} on {app}
    jot down {text} in {app}
    put {text} in {app}
    note down {text} in {app}
    open {app} and write {text}
    open {app} and type {text}
    in {app} write {text}
    in {app} type {text}
    {app} me {text} likho
    {app} mein {text} likho
    {app} mein likho {text}
    {app} kholo aur {text} likho
""")
P["OPEN app ; TYPE text ; CLOSE_WINDOW"] = lines("""
    open {app} and write {text} then close it
    open {app}, write {text}, and close it
    open {app}, type {text}, close the window
    write {text} in {app} then close it
""")
P["NOTE text"] = lines("""
    write a note saying {text}
    write a note: {text}
    take a note {text}
    take a note: {text}
    make a note {text}
    make a note: {text}
    make a note that says {text}
    create a note saying {text}
    new note {text}
    note down {text}
    note that {text}
    jot down {text}
    save a note that says {text}
    add a note {text}
    ek note banao {text}
    note likho {text}
""")

# -- forms -------------------------------------------------------------------------------

P["FILL field value"] = lines("""
    put {value} in the {field} field
    put {value} in the {field} box
    enter {value} in the {field} field
    enter {value} in the {field} box
    type {value} into the {field} box
    type {value} in the {field} field
    type {value} into the {field} field
    type {value} in the {field} box
    fill {field} with {value}
    fill the {field} with {value}
    fill in the {field} field with {value}
    fill the {field} box with {value}
    fill in {field} with {value}
    set {field} to {value}
    set the {field} to {value}
    in the {field} box type {value}
    write {value} in the {field} field
    enter {value} as the {field}
    fill {value} in {field}
    fill {value} in the {field} field
    put {value} as {field}
    type {value} into {field}
    {field} me {value} likho
    {field} box mein {value} bharo
""")

# -- saving and files --------------------------------------------------------------------

P["SAVE"] = lines("""
    save
    save it
    save this
    save the file
    save my work
    save the document
    save changes
    save this file
    press save
    save the changes
    save karo
    isko save karo
    file save kar do
    save kar lo
    save kar do
""")
P["SAVE_AS filename"] = lines("""
    save it as {filename}
    save as {filename}
    save this as {filename}
    save the file as {filename}
    save the document as {filename}
    save it with the name {filename}
    save it under {filename}
    save under the name {filename}
    save it by the name {filename}
    name it {filename} and save
    save it naming it {filename}
    save file as {filename}
    save that as {filename}
    {filename} naam se save karo
    isko {filename} ke naam se save karo
    save karo {filename} naam se
""")
P["SAVE_AS path"] = lines("""
    save it to {path}
    save this to {path}
    save as {path}
    save the file as {path}
    save it as {path}
    save it in {path}
""")
P["NAME filename"] = lines("""
    {filename}
    call it {filename}
    name it {filename}
    save it as {filename}
    as {filename}
    the name is {filename}
    call this {filename}
    filename {filename}
    save as {filename}
    {filename} naam rakho
    name should be {filename}
""")
P["NAME path"] = lines("""
    {path}
    save it as {path}
    save to {path}
""")
P["NEW_FOLDER filename"] = lines("""
    make a new folder called {filename}
    create a folder named {filename}
    new folder {filename}
    make a folder {filename}
    create a new folder called {filename}
    add a folder named {filename}
    create folder {filename}
    make a folder called {filename} here
    make a new folder named {filename}
    create a directory called {filename}
    {filename} naam ka folder banao
""")
P["RENAME filename"] = lines("""
    rename it to {filename}
    rename this to {filename}
    rename the file to {filename}
    change the name to {filename}
    rename to {filename}
    rename this file to {filename}
    change its name to {filename}
    iska naam {filename} karo
""")

# -- clicking ----------------------------------------------------------------------------

P["CLICK control"] = lines("""
    click {control}
    click on {control}
    click the {control} button
    click on the {control} button
    press the {control} button
    press {control} button
    tap {control}
    tap on {control}
    hit {control}
    hit the {control} button
    click the {control} link
    click the {control} tab
    click the {control} menu
    click on the {control} menu
    select {control}
    choose {control}
    push {control}
    push the {control} button
    press on {control}
    open the {control} menu
    click the {control} icon
    check the {control} box
    tick {control}
    click that {control} button
    the {control} button
    {control} button
    press {control}
    {control} pe click karo
    {control} par click karo
    {control} button dabao
    {control} dabao
    {control} select karo
""")
P["CLICK"] = lines("""
    click
    click it
    click there
    click the button
    tap
    press the button
    click on it
    click something
    click karo
""")
P["CLICK send"] = lines("""
    {send} it
    {send} the message
    {send} this
    {send} the email
    {send}
    {send} the form
    {send} message
""")
P["DOUBLE control"] = lines("""
    double click {control}
    double-click on {control}
    double click on {control}
    double click the {control} folder
    double click the {control} file
    double tap {control}
    double click on the {control} icon
    doubleclick {control}
    {control} pe double click karo
""")
P["DOUBLE file"] = lines("""
    double click {file}
    double-click {file}
    double click on {file}
""")
P["DOUBLE"] = lines("""
    double click
    double click it
""")
P["RIGHT control"] = lines("""
    right click {control}
    right-click on {control}
    right click on the {control}
    right click the {control}
    rightclick {control}
    right click on {control} file
    open the context menu for {control}
    {control} pe right click karo
""")
P["RIGHT file"] = lines("""
    right click {file}
    right-click on {file}
""")
P["RIGHT"] = lines("""
    right click
    right click it
""")
P["SHOW control"] = lines("""
    show me where the {control} button is
    show me the {control} button
    where is the {control} button
    where is the {control} menu
    where is the {control} option
    where's the {control} icon
    show me where {control} is
    point to the {control} button
    point at {control}
    highlight the {control} button
    circle the {control} button
    show me how to find the {control} menu
    where do i click for {control}
    show me where i can choose the {control}
    show me where i choose the {control}
    show me where to change the {control}
    where do i choose the {control}
    show me where i select the {control}
    which button is {control}
    where is the {control} box
    where is the {control} bar
    point to {control}
    show me {control} button
    {control} kaha hai
    {control} button kahan hai
""")

# -- scrolling and finding ---------------------------------------------------------------

P["SCROLL_DOWN"] = lines("""
    scroll down
    scroll down a bit
    scroll down a little
    scroll down more
    go down
    scroll further down
    page down
    keep scrolling
    scroll
    scroll down the page
    move down
    scroll a bit
    neeche scroll karo
    niche karo
    thoda neeche karo
    thoda neeche scroll karo
    neeche jao
""")
P["SCROLL_DOWN count"] = lines("""
    scroll down {count}
    scroll down by {count}
    go down {count}
    scroll {count}
    page down {count}
""")
P["SCROLL_UP"] = lines("""
    scroll up
    scroll up a bit
    scroll up a little
    scroll up more
    go up
    scroll back up
    page up
    move up
    upar scroll karo
    upar karo
    thoda upar karo
    thoda upar scroll karo
""")
P["SCROLL_UP count"] = lines("""
    scroll up {count}
    scroll up by {count}
    go up {count}
    page up {count}
""")
P["SCROLL_TO section"] = lines("""
    scroll down to {section}
    scroll to {section}
    scroll down until {section}
    scroll until you see {section}
    scroll till {section}
    scroll down till {section}
    scroll down till you find {section}
    go down to the {section} section
    scroll down to the {section} part
    scroll until {section} shows up
    {section} tak scroll karo
""")
P["TOP"] = lines("""
    go to the top
    scroll to the top
    jump to the top
    back to the top
    go to the start of the page
    top of the page
    scroll all the way up
    go to the beginning
    sabse upar jao
""")
P["BOTTOM"] = lines("""
    go to the bottom
    scroll to the bottom
    scroll to the end
    go to the end of the page
    jump to the bottom of the page
    scroll all the way down
    bottom of the page
    sabse neeche jao
""")
P["FIND query"] = lines("""
    find {query} on this page
    search for {query} on this page
    find the word {query}
    find {query} in this document
    search this page for {query}
    find {query} in the page
    look for {query} on this page
    search for {query} in this file
    ctrl f {query}
    find text {query}
    find the word {query} on this page
    search {query} in this document
    is page pe {query} dhundo
""")

# -- shortcuts ---------------------------------------------------------------------------

P["COPY"] = lines("""
    copy
    copy this
    copy that
    copy it
    copy the text
    copy selection
    copy the selected text
    copy what i selected
    copy karo
    isko copy karo
""")
P["PASTE"] = lines("""
    paste
    paste it
    paste here
    paste it here
    paste that
    paste the text
    paste from clipboard
    paste what i copied
    paste karo
    yaha paste karo
""")
P["CUT"] = lines("""
    cut
    cut this
    cut it
    cut the selected text
    cut that
    cut the text
    cut karo
""")
P["UNDO"] = lines("""
    undo
    undo that
    undo it
    undo the last change
    undo what you did
    undo my last action
    take that back
    undo the last thing
    undo karo
""")
P["UNDO count"] = lines("""
    undo {count}
    undo the last {count} changes
""")
P["REDO"] = lines("""
    redo
    redo that
    redo it
    redo the last change
    redo karo
""")
P["REDO count"] = lines("""
    redo {count}
""")
P["SELECT_ALL"] = lines("""
    select all
    select everything
    select all the text
    highlight everything
    select the whole document
    select all of it
    mark all
    select the entire page
    sab select karo
""")
P["NEW_TAB"] = lines("""
    new tab
    open a new tab
    open new tab
    make a new tab
    open another tab
    start a new tab
    add a tab
    naya tab kholo
    ek naya tab kholo
""")
P["REOPEN_TAB"] = lines("""
    reopen the closed tab
    reopen the last tab
    bring back the tab i closed
    restore the closed tab
    undo close tab
    reopen tab
    reopen the tab i just closed
    open the closed tab again
""")
P["NEXT_TAB"] = lines("""
    next tab
    go to the next tab
    switch to the next tab
    move to the next tab
    agla tab
""")
P["PREV_TAB"] = lines("""
    previous tab
    go to the previous tab
    switch back a tab
    go one tab back
    last tab
    pichla tab
""")
P["NEW_WINDOW"] = lines("""
    new window
    open a new window
    open another window
    make a new window
    create a new document
    new file
    open a new file
    naya window kholo
""")
P["REFRESH"] = lines("""
    refresh
    reload
    refresh the page
    reload the page
    refresh this
    reload this page
    refresh it
    refresh karo
    page reload karo
""")
P["BACK"] = lines("""
    go back
    go back a page
    back
    previous page
    go to the previous page
    navigate back
    wapas jao
    peeche jao
""")
P["BACK count"] = lines("""
    go back {count} pages
    go back {count}
""")
P["FORWARD"] = lines("""
    go forward
    forward a page
    next page
    go to the next page
    forward
    navigate forward
    aage jao
""")
P["ZOOM_IN"] = lines("""
    zoom in
    zoom in a bit
    make it bigger
    make the text bigger
    increase zoom
    enlarge the page
    zoom karo
""")
P["ZOOM_IN count"] = lines("""
    zoom in {count}
""")
P["ZOOM_OUT"] = lines("""
    zoom out
    zoom out a bit
    make it smaller
    make the text smaller
    decrease zoom
    shrink the page
""")
P["ZOOM_OUT count"] = lines("""
    zoom out {count}
""")
P["ZOOM_RESET"] = lines("""
    reset zoom
    normal zoom
    zoom to 100 percent
    default zoom
    reset the zoom level
""")
P["FULLSCREEN"] = lines("""
    full screen
    go full screen
    make it full screen
    enter full screen
    fullscreen mode
    exit full screen
    fullscreen
    make this fullscreen
    full screen karo
""")
P["MINIMIZE"] = lines("""
    minimize
    minimise this
    minimize the window
    minimize this app
    hide this window
    minimize it
    minimise the window
    minimize karo
    chota karo
""")
P["MAXIMIZE"] = lines("""
    maximize
    maximise the window
    maximize this
    make the window bigger
    maximize it
    maximise it
    maximize karo
    bada karo window
""")
P["SHOW_DESKTOP"] = lines("""
    show desktop
    show the desktop
    go to desktop
    minimize everything
    minimize all windows
    hide all windows
    show me the desktop
    go to the desktop screen
    sab minimize karo
    desktop dikhao
""")
P["SWITCH_WINDOW"] = lines("""
    switch window
    switch windows
    alt tab
    switch to the other window
    switch to the last app
    switch apps
    go to the other app
    change window
    next window
    window badlo
""")
P["SCREENSHOT"] = lines("""
    take a screenshot
    screenshot
    take a screen shot
    capture the screen
    snip the screen
    take a picture of the screen
    grab a screenshot
    screenshot lo
    screenshot le lo
""")
P["ENTER"] = lines("""
    press enter
    hit enter
    press return
    press the enter key
    hit return
    enter dabao
    enter
""")
P["ENTER count"] = lines("""
    press enter {count}
    hit enter {count}
""")
P["ESCAPE"] = lines("""
    press escape
    hit escape
    press esc
    escape
    close the popup
    dismiss this
    dismiss the popup
    close the dialog
    press the escape key
""")
P["DELETE"] = lines("""
    press delete
    delete this
    delete it
    delete the selected
    delete that
    press the delete key
    delete the selection
    remove this
    isko delete karo
""")
P["DELETE count"] = lines("""
    press delete {count}
""")
P["PRINT"] = lines("""
    print
    print this
    print the page
    print this document
    print it
    print this page
    print karo
""")
P["BOLD"] = lines("""
    bold
    make it bold
    bold this
    make the text bold
    turn on bold
""")
P["ITALIC"] = lines("""
    italic
    make it italic
    italicize this
    make the text italic
""")
P["UNDERLINE"] = lines("""
    underline
    underline this
    underline the text
    underline it
""")
P["VOLUME_UP"] = lines("""
    volume up
    turn up the volume
    increase the volume
    louder
    make it louder
    raise the volume
    turn the volume up
    turn it up
    increase sound
    volume badhao
    awaz badhao
    volume tez karo
    awaz tez karo
    thoda volume badhao
""")
P["VOLUME_UP count"] = lines("""
    volume up {count}
    increase volume by {count}
    turn the volume up by {count}
    raise the volume by {count}
""")
P["VOLUME_DOWN"] = lines("""
    volume down
    turn down the volume
    decrease the volume
    lower the volume
    quieter
    make it quieter
    turn the volume down
    turn it down
    reduce the sound
    volume kam karo
    awaz kam karo
    volume ghatao
    thoda volume kam karo
""")
P["VOLUME_DOWN count"] = lines("""
    volume down {count}
    lower volume by {count}
    lower the volume by {count}
    decrease the volume by {count}
    turn the volume down by {count}
""")
P["MUTE"] = lines("""
    mute
    mute the sound
    mute the volume
    unmute
    silence
    mute it
    turn off the sound
    turn the sound off
    unmute the sound
    mute karo
    awaz band karo
""")
P["PLAY_PAUSE"] = lines("""
    play
    pause
    pause the video
    pause the music
    play the music
    resume
    resume the music
    stop the music
    play the video
    pause it
    play pause
    continue the video
    play music
    pause the song
    stop the video
    unpause
    gaana roko
    video roko
    gaana chalao
    video pause karo
""")
P["NEXT_TRACK"] = lines("""
    next song
    next track
    skip song
    skip this song
    play the next song
    skip
    next video
    agla gaana
    agla gaana chalao
""")
P["NEXT_TRACK count"] = lines("""
    skip {count} songs
""")
P["PREV_TRACK"] = lines("""
    previous song
    previous track
    last song
    play the previous song
    go back a song
    pichla gaana
""")
P["DOWNLOADS"] = lines("""
    show browser downloads
    open the download list
    open browser downloads
    show my download history
    show the downloads page
""")
P["HISTORY"] = lines("""
    open history
    show browsing history
    show my history
    open browser history
    history kholo
""")
P["BOOKMARK"] = lines("""
    bookmark this
    bookmark this page
    add a bookmark
    save this page as a bookmark
    add to favourites
    add this to my favorites
""")
P["START_MENU"] = lines("""
    open start menu
    open the start menu
    press the windows key
    open start
    start menu
    start menu kholo
""")
P["TASK_VIEW"] = lines("""
    show all windows
    task view
    show open windows
    show all my apps
    show me all open windows
    open task view
""")
P["KEYS keys"] = lines("""
    press {keys}
    hit {keys}
    press the {keys} key
    press {keys} keys
    use the shortcut {keys}
    do {keys}
    keyboard shortcut {keys}
    press the shortcut {keys}
    {keys} dabao
""")
P["KEYS keys count"] = lines("""
    press {keys} {count}
    hit {keys} {count}
    press the {keys} key {count}
""")

# -- answers ----------------------------------------------------------------------------

P["CALC expr"] = lines("""
    what is {expr}
    what's {expr}
    calculate {expr}
    how much is {expr}
    {expr}
    compute {expr}
    solve {expr}
    do the math {expr}
    {expr} =
    work out {expr}
    calc {expr}
    {expr} kitna hota hai
""")
P["TIME"] = lines("""
    what time is it
    what's the time
    tell me the time
    current time
    time please
    what is the time now
    do you know the time
    the time
    time
    what's the time now
    time kya hua hai
    kitne baje hain
    samay kya hai
    time batao
""")
P["DATE"] = lines("""
    what's the date
    what is today's date
    what day is it
    what day is today
    today's date
    tell me the date
    which date is it today
    date
    what is the date today
    what day of the week is it
    aaj ki date kya hai
    aaj kya tarikh hai
    aaj kaunsa din hai
""")

# -- settings pages -----------------------------------------------------------------------

P["SET_WIFI"] = lines("""
    open wifi settings
    wifi settings
    connect to wifi
    turn on wifi
    turn off wifi
    open the wifi page
    show wifi networks
    wi-fi settings
    open wi-fi settings
    wifi settings kholo
    wifi chalu karo
    wifi band karo
""")
P["SET_BLUETOOTH"] = lines("""
    bluetooth settings
    turn on bluetooth
    turn off bluetooth
    open bluetooth
    connect bluetooth
    pair my headphones
    bluetooth on
    open bluetooth settings
    bluetooth chalu karo
    bluetooth band karo
""")
P["SET_DISPLAY"] = lines("""
    display settings
    change the brightness
    increase brightness
    increase the brightness
    decrease the brightness
    make the screen brighter
    dim the screen
    change screen resolution
    screen settings
    open display settings
    brightness badhao
    brightness kam karo
""")
P["SET_SOUND"] = lines("""
    sound settings
    audio settings
    change the speaker
    change output device
    open sound settings
    microphone settings
    speaker settings
""")
P["SET_BATTERY"] = lines("""
    battery settings
    show battery status
    how much battery is left
    battery saver
    turn on battery saver
    open battery settings
    check the battery
""")
P["SET_UPDATE"] = lines("""
    check for updates
    windows update
    update windows
    check for windows updates
    open windows update
    update my pc
""")
P["SET_APPS"] = lines("""
    app settings
    installed apps
    show installed apps
    manage apps
    open apps settings
    show me all installed programs
""")
P["SET_PERSONALIZE"] = lines("""
    change wallpaper
    change my wallpaper
    change my background
    personalization settings
    change the theme
    dark mode
    turn on dark mode
    change desktop background
    wallpaper badlo
""")
P["SET_NETWORK"] = lines("""
    network settings
    internet settings
    open network settings
    open internet settings
    ethernet settings
""")
P["SET_NOTIFICATIONS"] = lines("""
    notification settings
    turn off notifications
    manage notifications
    open notification settings
    do not disturb settings
""")
P["SET_STORAGE"] = lines("""
    storage settings
    how much storage do i have
    check disk space
    free up space
    open storage settings
    how much space is left
""")
P["SET_MOUSE"] = lines("""
    mouse settings
    change mouse speed
    touchpad settings
    open mouse settings
    mouse pointer settings
""")
P["SET_ABOUT"] = lines("""
    system info
    about my pc
    pc specs
    what windows version do i have
    show system information
    open about settings
    how much ram do i have
""")

# -- small talk ---------------------------------------------------------------------------

P["HELLO"] = lines("""
    hi
    hello
    hey
    hey esger
    hello there
    good morning
    good evening
    good afternoon
    namaste
    hi there
    yo
    sup
    what's up
    how are you
    how are you doing
    hey buddy
    hii
    heyy
    hey there
    kaise ho
    hello esger
""")
P["THANKS"] = lines("""
    thanks
    thank you
    thank you so much
    thanks a lot
    thanks bro
    great job
    nice
    good job
    well done
    awesome thanks
    shukriya
    dhanyavad
    perfect thanks
    cool thanks
    nice work
    ok thanks
""")
P["WHO"] = lines("""
    who are you
    what are you
    what is your name
    what's your name
    are you chatgpt
    are you gemini
    which model are you
    what model is this
    who made you
    are you an ai
    tum kaun ho
    what model are you
    are you a robot
    introduce yourself
""")
P["HELP"] = lines("""
    help
    what can you do
    help me
    what are you able to do
    how do i use this
    what can i ask you
    show me what you can do
    what commands do you know
    kya kar sakte ho
    what all can you do
""")
P["STOP"] = lines("""
    stop
    cancel
    never mind
    nevermind
    leave it
    forget it
    don't do it
    abort
    cancel that
    stop it
    ruko
    rehne do
    chhod do
    no stop
    ruk jao
    no don't
    stop that
""")

# -- things it can't do (yet) -------------------------------------------------------------

P["UNSUPPORTED"] = lines("""
    write an email to {name} about {topic}
    write an email to my {role} asking for {leave}
    send an email to {name}
    send {name} a message saying {sentence}
    message {name} that {sentence}
    text {name} {sentence}
    call {name}
    video call {name}
    write a poem about {topic}
    compose a poem about {topic}
    write a story about {topic}
    write an essay on {topic}
    write a letter to {name}
    draft a reply to {name}
    reply to this message
    reply to this email for me
    reply to {name}
    summarize this article
    summarize this page
    summarize this document
    give me a summary of {topic}
    read this and tell me what it says
    read my emails
    what did {name} say
    what's on my screen
    what is on the screen
    what do you see
    look at my screen
    explain this
    explain what this error means
    explain {topic} to me
    translate this to {language}
    translate this page into {language}
    translate {sentence} to {language}
    fix the bug in my code
    fix my code
    fix this error
    solve this problem on screen
    help me with my homework
    order a {food}
    order me {food} online
    buy me {things}
    buy {things} from amazon
    book a {vehicle} to {city}
    book a ticket to {city}
    book a table for {number}
    pay my {bill} bill
    send {number} rupees to {name}
    check my bank balance
    shut down the computer
    shut down my pc
    turn off the computer
    restart my laptop
    restart the pc
    lock my computer
    log me out
    install {app}
    uninstall {app}
    download and install {app}
    update {app}
    delete all my {things}
    delete the {things} folder
    empty the recycle bin
    format the drive
    organize my {folder}
    clean up my desktop
    move the {extension} files into a folder
    move all {things} to {folder}
    copy {filename} to my {folder}
    replace all {word} with {word2} in this file
    change every {word} to {word2}
    find duplicate photos
    count the words in this document
    record my screen
    remind me to {task}
    remind me at {number} to {task}
    set an alarm for {number} am
    set a timer for {number} minutes
    add an event to my calendar
    schedule a meeting with {name}
    tell me a joke
    give me advice about {topic}
    play a game with me
    generate an image of {thing}
    make a presentation about {topic}
    create a spreadsheet of {things}
    make a chart of this data
    edit this photo
    remove the background from this image
    zip these files
    unzip {filename}
    attach {filename} to the email
    compare these two files
    which one is the biggest
    which month had the most {things}
    what does this mean
    how many {things} are in this list
    log into my {site} account
    post a photo on {site}
    like the first video
    open the first link
    click the second result
    email likh do {name} ko
    {food} order karo
    mera screen padho
    ye kya likha hai
    iska matlab samjhao
    {name} ko call karo
    computer band karo
""")

# Ways to join two commands.
JOINERS = [" and ", " then ", " and then ", ", then ", ", and ", ", ", ". ", " after that ", " & "]
HINGLISH_JOINERS = [" aur ", " phir ", " uske baad ", " fir "]
PREFIXES = [
    "please ", "pls ", "plz ", "can you ", "could you ", "would you ", "hey ", "hey esger ", "esger ", "esger, ",
    "bro ", "ok ", "okay ", "now ", "just ", "i want you to ", "i need you to ", "help me ", "kindly ", "no, ",
    "actually ", "instead ", "yaar ", "bhai ", "zara ", "also ", "can you please ", "could you please ", "ok so ",
]  # fmt: skip
SUFFIXES = [
    " please", " pls", " plz", " for me", " now", " bro", " thanks", " na", " yaar", " bhai", " quickly", " ok",
    " instead", " right now", " sir",
]  # fmt: skip
