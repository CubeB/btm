#!/bin/bash
rsync -a --delete --exclude target /mnt/c/BTM/sim/ ~/sim-scratch/ && cd ~/sim-scratch && . ~/.cargo/env && nice -n 19 cargo test -j 2 "$@"
