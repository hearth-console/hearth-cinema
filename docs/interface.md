# The interface of the applications

An application of Hearth looks, answers and speaks as the console does, so that a player who knows one knows them all.

**What is the same everywhere** is written once, in [`hearth-design`](https://github.com/hearth-console/hearth/tree/main/crates/hearth-design) or in `kit-ui/`, where it goes as soon as a second application needs it: the home with its menu and rows, how the focus moves and shows itself, the buttons and their hints, menus, dialogs, settings, linking a server, the on-screen keyboard, motion and sounds.

**What an application decides** is what its content asks for: turning a page, playing a film, following the words of a song. There, the best way to read, watch or listen wins over likeness. A difference has a reason that the player would give too.

The rules on buttons are those of Hearth's [button grammar](https://github.com/hearth-console/hearth/blob/main/docs/design/navigation.md#button-grammar), and those on wording those of its [review checklist](https://github.com/hearth-console/hearth/blob/main/docs/design/review-checklist.md#words).

## Words

The same action or state has the same words in every application, and those of Hearth's interface where it has some. A new shared word is added here in the pull request that first uses it.

### Actions

| English | French | For |
|---|---|---|
| Choose | Choisir | The hint of A on an entry, a row or a choice; on a button, it is the label of the button |
| Open | Ouvrir | The hint of A on a card |
| Back | Retour | The hint of B, except where it goes to the menu or the home, cancels, quits, or closes what covers the screen |
| Menu, Home | Menu, Accueil | The hint of B on a page of the menu, and in the menu of another page than the home |
| Cancel | Annuler | The hint of B while something is typed or waited for, the button of a dialog that changes nothing, and the round button that gives up a download |
| Resume | Reprendre | Going on where one stopped |
| At 45:10, on this device; Page 12, on another device; From the start; At the start; At the end | À 45:10, sur cet appareil ; Page 12, sur un autre appareil ; Depuis le début ; Au début ; À la fin | The answers to “Where do you want to resume?”, when one went on in both places. A novel says how much of it is read: At 40% |
| Restart | Depuis le début | Starting over |
| Watch, Read, Listen | Regarder, Lire, Écouter | Starting something, by the application |
| Download | Télécharger | Copying from a server, to use without it |
| Cancel the download | Annuler le téléchargement | |
| Remove the download | Supprimer le téléchargement | |
| Download started, Download cancelled | Téléchargement lancé, Téléchargement annulé | What is said for a moment after an entry of the options |
| Remove | Supprimer | The button of a dialog that removes something |
| My list, Add to my list, Remove from “…” | Ma liste, Ajouter à ma liste, Retirer de « … » | What only leaves a list is « retiré »; what leaves the disk is « supprimé » |
| Search | Rechercher | |
| Settings | Paramètres | Those of the application, never « Réglages » |
| Link a … server | Relier un serveur de … | The first time |
| Sign in, Sign out | Se connecter, Se déconnecter | An account |
| Change account | Changer de compte | |
| Sign in again | Se reconnecter | An account that the server does not accept any more |
| Rename | Renommer | A server, by the name it is shown with |
| Try again | Réessayer | After a failure |
| Update, Later | Mettre à jour, Plus tard | A newer version of the application |
| Not now, Allow | Pas maintenant, Autoriser | A permission |
| Close | Fermer | Leaving what is open inside the application |
| Quit | Quitter | Leaving the application |

### Actions on music

| English | French | For |
|---|---|---|
| Shuffle, Play in order | Aléatoire, Dans l’ordre | Turning it on, and off |
| Repeat, Repeat one, Stop repeating | Répéter, Répéter le titre, Ne plus répéter | One after the other |
| Previous, Next | Précédent, Suivant | A song |
| Lyrics, Queue, Cover | Paroles, File d’attente, Pochette | What is shown of what plays |
| Listen from here | Écouter à partir d’ici | From a line of the lyrics |
| Play next | Écouter ensuite | |
| Add to the queue, Remove from the queue | Ajouter à la file d’attente, Retirer de la file d’attente | |

### States and rows

| English | French | For |
|---|---|---|
| Home | Accueil | |
| Continue watching, reading, listening | Reprendre | The row of what is under way |
| Recently played | Écoutés récemment | |
| Albums, Artists, Songs | Albums, Artistes, Titres | The pages of the menu for music, and what its search finds |
| Playlists, My list | Playlists, Ma liste | The page of the menu, and in it the songs that were added to the list |
| Various artists, Other songs | Artistes divers, Autres titres | An album without a single artist, and what is outside any album |
| Now playing, Up next | En cours de lecture, À suivre | |
| Recently added | Ajoutés récemment | In the gender of what the row holds |
| Downloaded | Téléchargés | A row, or what is told of one item; in the gender of what it holds |
| Waiting | En attente | A download that has not started |
| On the USB drive | Sur la clé USB | |
| Not enough space | Pas assez d’espace | |
| Not allowed by your server | Refusé par votre serveur | A download |
| No longer available | Plus disponible | |
| Paused | En pause | |
| The … server isn't answering. | Le serveur de … ne répond pas. | The only one |
| The “…” server isn't answering. | Le serveur « … » ne répond pas. | One of several, by its name |
| Connecting…, Connected, Not answering, Sign in again, In trouble | Connexion…, Connecté, Ne répond pas, Se reconnecter, En difficulté | How a server of the list stands |
| Servers | Serveurs | The list of those that are linked |
| The certificate of this server cannot be trusted. | Le certificat de ce serveur n’est pas fiable. | |
| The name or the password is wrong. | Le nom ou le mot de passe est incorrect. | |
| Something went wrong on the server. Try again. | Le serveur a rencontré un problème. Réessayez. | |
| damaged | endommagé | A file |

### Rules

- **No machine is named.** An application also runs on a phone or a computer, so it says neither “console” nor “device”: “Downloaded” is enough.
- **A dialog asks a question that names its object**, and its buttons say what they do: “Remove the download?”, with “Cancel” and “Remove”. The safe button is on the left and has the focus. “Keep”, “Stay”, “Yes” and “No” are never buttons of a dialog.
- **The viewer, reader or listener is addressed** as “vous” in French.
- **French typography**: the apostrophe is ’, and a no-break space comes before `:`, `?`, `!`, `;`, `%` and `»`, and after `«`.
- **The on-screen keyboard** has the words of Hearth's: “Done” is « OK ».

## Touch

An application that a finger can use does all of it by touch, and nothing less with a controller.

- **A tap does what A does** on what it touches, whatever had the focus. A tap beside what covers the screen closes nothing by surprise: a dialog waits for one of its buttons.
- **The first touch hides the focus and the hints**, and the first button pressed brings both back, on what a finger used last.
- **What does not fit scrolls** under the finger, and only there: no other gesture does anything that a button on the screen does not.
- **Back** is a button at the top left of what is opened from a page of the menu. It goes back one level, as Android's own gesture does; from a page of the menu, that gesture goes to the home, then out.
- **Quit** is at the end of the line of the title of the settings (`QuitButton`), never beside what is used often. Android has its own gesture for it.
- **The keyboard of the system** types on a phone or a tablet that runs Android (`SystemField`), with its “Search” or “Done” key. A controller has Hearth's own keyboard, as on a television, and so does a finger where the system has none.

## What can be done with a page

The page of a film, a series, a comic or an album starts with one line of buttons, `ActionStack`, on every screen:

- **The main button** is a pill with an icon and a verb: Watch, Resume, Read, Listen. It has the focus first.
- **The others** are beside it, each an icon on a disc over its name, of a word or two: Download, My list, Episodes. They never take a line each.
- **There are four at most**: the last one, “More”, opens a menu of the rarer ones.

What the page holds comes next.

## Upright windows

A phone or a tablet held upright has the same pages, words and order as a television, laid out for a thumb:

- **The pages of the menu** are at the bottom, with an icon and a name each. The settings and the search stay at the top.
- **The page scrolls as a whole**, the picture of the title with it.
- **What is side by side goes one under the other**: the question over its answers, the seasons over the episodes. The directions of a controller follow.
- **The main button of a page** goes from one margin to the other, over the round ones.
- **One margin** on each side holds the words, the covers and the discs of the icons. What lights up under a word, such as a line of the settings, goes past it, and so do rows, up to the edge of the screen. There the last card is clearly cut, so that the row is seen to go on.
- **A phone** keeps its pages upright, and what it plays lies down. A tablet turns freely, and has the layout of a television when it lies down.
- **The bars of the system** stay over the pages, and leave a film. What is read or touched keeps out of them with `SafeArea`; the pictures go under them, with `Bleed`.
- **Sizes** come from `WindowMetrics`, so that nothing is too small to read or to touch.

## Buttons

A acts on what has the focus, and B goes back one level: from what a page of the menu shows to the menu, then to the home when another page is open, and from the home out, which an application asks to confirm. No other button is needed for anything. An application may have shortcuts, which mean the same thing in all of them:

| Button | Does |
|---|---|
| ≡ | Opens the options of the card that has the focus |
| Y | Does the single action of the screen, such as going to what plays |
| L1, R1 | Go to the previous or next page of the menu |
