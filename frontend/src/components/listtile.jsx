import "../components/component.css";
import DropDown from './DropDown';

function ListTile({ leading, dropdownOptions, selected, onChange }) {
    return (
        <div className="bg-[#151f2a] flex items-center justify-between p-[18px] text-[#c7d5e0] w-full border-t border-b border-[#23262e] px-[0px] py-[6px]">
            <span className="text-[#c7d5e0] font-bold">{leading}</span>
            {dropdownOptions && dropdownOptions.length > 0 && (
                <DropDown
                    options={dropdownOptions}
                    selected={selected}
                    onChange={
                        onChange ? onChange : (value) => console.log("Selected:", value)}
                />
            )}
        </div>
    );
}

export default ListTile;