import React, { useEffect, useState } from 'react';
import { ListInstalledProtonVersions, UninstallProtonVersion } from '../../wailsjs/go/main/App';
import ListTile from './ListTile';
import Button from './Button';

function InstalledPanel() {
    const [installedVersions, setInstalledVersions] = useState([]);

    useEffect(() => {
        ListInstalledProtonVersions().then(setInstalledVersions);
    }, []);

    const handleUninstall = (version) => {
        UninstallProtonVersion(version).then(() => {
            setInstalledVersions(installedVersions.filter(v => v !== version));
        });
    };

    return (
        <div className='px-[10px] py-[8px] mx-[20px]'>
            <h2 className='text-[1.4rem] text-[#c7d5e0] font-bold mb-[20px]'>Installed</h2>
            <div className='flex flex-col gap-[4px]'>
                {(
                    installedVersions.map((version, index) => (
                        <ListTile
                            key={index}
                            leading={version}
                            trailing={
                                <Button label="Uninstall" onClick={() => handleUninstall(version)} />
                            } />
                    ))
                )}

            </div>
        </div>
    );
}

export default InstalledPanel;