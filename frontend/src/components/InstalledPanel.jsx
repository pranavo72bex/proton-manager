import React, { useEffect, useState } from 'react';
import { ListInstalledProtonVersions, UninstallProtonVersion } from '../../wailsjs/go/main/App';
import ListTile from './ListTile';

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
        <div className='px-[10px] py-[8px]'>
            <h2 className='text-[1.4rem] text-[#c7d5e0] font-bold mb-[4px]'>Installed</h2>
            <div className='flex flex-col gap-[4px]'>
                {(
                    installedVersions.map((version, index) => (
                        <ListTile
                            key={index}
                            version={version}
                            trailing={
                                <button
                                    className='ml-[4px] px-[4px] rounded bg-[#23262e] text-[#66c0f4] font-semibold hover:bg-[#151f2a] transition'
                                    onClick={() => handleUninstall(version)}
                                >
                                    Uninstall
                                </button>

                            } />
                    ))
                )}

            </div>
        </div>
    );
}

export default InstalledPanel;