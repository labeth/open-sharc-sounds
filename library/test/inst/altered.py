# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
# SPDX-License-Identifier: GPL-3.0-or-later
"""A sound of the library with something else at one place of its source, for tests that ask what a part of it does."""
import shutil
import tempfile
from pathlib import Path
from typing import NamedTuple

from sound import LIBRARY


class Change(NamedTuple):
    """`other` for `text`, in the sound's own file or in the file `lib` of library/lib."""
    text: str
    other: str
    lib: str = ''

    # TRLC-LINKS: REQ-SND-885
    def made(self, source):
        """The source with the change; it holds the text once."""
        if source.count(self.text) != 1:
            raise ValueError('%d times in the source: %s' % (source.count(self.text), self.text))
        return source.replace(self.text, self.other)


# TRLC-LINKS: REQ-SND-885
def altered(path, tmp, change):
    """A copy of a sound in a folder of its own."""
    folder = Path(tempfile.mkdtemp(dir=tmp))
    copy = folder / (folder.name + path.suffix)
    source = path.read_text()
    if path.suffix == '.c':
        shutil.copy(path.with_suffix('.ui.json'), copy.with_suffix('.ui.json'))
        for header in (*path.parent.glob('*.h'), *(LIBRARY / 'lib').glob('*.h')):
            shutil.copy(header, folder)
    if change.lib:
        (folder / change.lib).write_text(change.made((LIBRARY / 'lib' / change.lib).read_text()))
    copy.write_text(source if change.lib else change.made(source))
    return copy
