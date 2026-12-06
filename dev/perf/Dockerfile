# Image for the no-GPU measurements (dev/perf/container.sh): the dev image plus a virtual X server.
# xdotool finds the mapped window by pid; procps gives ps; x11-utils gives xrdb; python3 reads JSON/CSV.
FROM sentinel-dev:1.95-gtk
RUN apt-get update && apt-get install -y --no-install-recommends \
    xvfb xdotool x11-utils procps curl \
    && rm -rf /var/lib/apt/lists/*
