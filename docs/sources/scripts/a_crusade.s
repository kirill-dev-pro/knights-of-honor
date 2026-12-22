module a_crusade;

void main(long hArmy)
{
  CArmy *pArmy;
  do {
    this->Sleep(5000);
    
    //Getting the army
    pArmy = HMO(hArmy); 
    
  }while (pArmy && pArmy->CrusadeTick());
  
  if (pArmy)
    pArmy->ConvertMarshal();
    
  return 0;
};