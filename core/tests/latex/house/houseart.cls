\NeedsTeXFormat{LaTeX2e}
\ProvidesClass{houseart}[2026/01/01 A house style]
\LoadClass[10pt,twocolumn]{article}
\RequirePackage[letterpaper,margin=1.9cm]{geometry}
\RequirePackage{helvet}\renewcommand{\familydefault}{\sfdefault}
\RequirePackage{xcolor,titlesec,fancyhdr}
\definecolor{house}{HTML}{0B5C6B}
\titleformat{\section}{\large\bfseries\color{house}}{\thesection}{1em}{\MakeUppercase}
\titleformat{\subsection}{\normalsize\itshape}{\thesubsection}{1em}{}
\pagestyle{fancy}\fancyhf{}
\lhead{House Journal}\rhead{\thepage}
\setlength{\parindent}{0pt}\setlength{\parskip}{6pt}
\newcommand{\affil}[1]{\gdef\@affil{#1}}
\newcommand{\important}[1]{\textcolor{house}{\textbf{#1}}}
