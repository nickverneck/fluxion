# Superseded manually labeled captures

These were the first source-matched screenshot runs. The idle images were
correct, but the 1256×756 pointer coordinate selected Outbound while the
metadata initially claimed Return. That state was later manually relabeled as
Outbound; the captures lacked a live AT-SPI assertion before saving. The
hardened helper now verifies the selected TreeItem and inspector before it
writes a role-labeled screenshot. Use the sibling `verified-native-vec/` and
`verified-native-array/` folders for the checked comparison.
