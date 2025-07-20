import React from 'react';
import DropDown from './dropDown';

function ListTile({ leading, dropdownOptions, selected, onChange, trailing }) {
    return (
        <div className="bg-[#151f2a] flex items-center justify-between p-[18px] text-[#c7d5e0] w-full border-t border-b border-[#23262e] px-0 py-[6px]">
            <span className="text-[#c7d5e0] font-bold">{leading}</span>
            {dropdownOptions && dropdownOptions.length > 0 ? (
                <DropDown
                    options={dropdownOptions}
                    selected={selected}
                    onChange={onChange ? onChange : (value) => console.log("Selected:", value)}
                />
            ) : trailing ? (
                trailing
            ) : null}
        </div>
    );
}

export default ListTile;