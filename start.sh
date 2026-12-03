#!/usr/bin/env bash

## Title: /punch_gui/start.sh
## Description: Start the Punch GUI Rust application
## Author: Joseph Harry <findarato@gmail.com>
## Copyright (C): Joseph Harry 2026
## Date: 2026-12-01
## 
## This program is free software; you can redistribute it and/or modify
## it under the terms of the GNU General Public License as published by
## the Free Software Foundation; either version 2 of the License, or
## (at your option) any later version.
## This program is distributed in the hope that it will be useful,
## but WITHOUT ANY WARRANTY; without even the implied warranty of
## MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
## GNU General Public License for more details.
## You should have received a copy of the GNU General Public License along
## with this program; if not, write to the Free Software Foundation, Inc.
## 51 Franklin Street, Fifth Floor, Boston, MA 02110-1301 USA.

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Build if binary doesn't exist
if [ ! -x "$DIR/target/release/punch-gui" ]; then
    echo "Building Punch GUI (Rust)…"
    cargo build --release
fi

exec "$DIR/target/release/punch-gui" "$@"
