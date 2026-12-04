#!/bin/sh
i=0
while [ "$i" -lt 7000 ]; do
    printf '0123456789'
    i=$((i + 1))
done
