import React from 'react';
import ListTile from './listtile';

function MainPanel() {
    return (
        <div>
            <div className="main-panel-header">
                <h2>Installed</h2>
                <ListTile leading="Proton 8.0" installed={true} />
            </div>
            <div>
                <h2>
                    Available Version
                </h2>
            </div>
        </div>
    );
}

export default MainPanel;