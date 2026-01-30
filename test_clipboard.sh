#!/bin/bash

# Test script for clipboard monitoring
# Usage: ./test_clipboard.sh

echo "This script will copy 5 items to clipboard with delays"
echo "Make sure clipboard-terminal is running in another terminal!"
echo ""
echo "Press Enter to start..."
read

echo "Copying: 111"
echo "111" | wl-copy
sleep 1

echo "Copying: 222"
echo "222" | wl-copy
sleep 1

echo "Copying: 333"
echo "333" | wl-copy
sleep 1

echo "Copying: 444"
echo "444" | wl-copy
sleep 1

echo "Copying: 555"
echo "555" | wl-copy
sleep 1

echo ""
echo "Done! Check the clipboard-terminal output."
echo "You should see all 5 items: 111, 222, 333, 444, 555"
