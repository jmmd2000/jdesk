const logLines = Array.from({ length: 60 }, (_, index) => `2027-01-31T09:${String(index).padStart(2, "0")}:00Z info backed up to 2027-01-31.sqlite`);

/** A report as the helper writes it. */
export const reportText = `jdesk report, 2027-01-31T10:00:00Z

## Versions

jdesk          1.2.3
Window         1.2.3
Browser        Edge 143, build 1798756319858
Windows        25H2, build 26200.7462
WSL            2.6.3
Linux          Ubuntu 24.04.3 LTS
Kernel         6.18.33.2-microsoft-standard-WSL2

## PC

load 3.20 on 8 cores
MemTotal:       16303488 kB
MemAvailable:    7340032 kB

## Crashes

None

## helper.log

2027-01-31T09:00:00Z info the log of jdesk 1.2.3
2027-01-31T09:00:02Z warn page /chat: an error that nothing caught, TypeError "is not a function" at /_app/immutable/bundle.js:1:200, 3 times (2027-01-31T09:00:01Z, Edge 143, build 1798756319858)
${logLines.join("\n")}
`;
